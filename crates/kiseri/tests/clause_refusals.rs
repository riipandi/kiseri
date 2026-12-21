//! The refusals and hooks a database that is neither Postgres nor SQLite needs, over a test dialect
//! that compiles like Postgres and refuses what DuckDB does: `insert or abort|fail|rollback`,
//! `auto_increment`, identity and `stored` columns, foreign-key actions that change rows, and
//! savepoints and isolation levels. It also writes JSON references inside parentheses.

mod common;

use std::sync::{Arc, Mutex};

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{BoxFuture, BoxStream, DatabaseConnection, Driver, NoDriver, QueryResult, TransactionSettings};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::operation_node::OnModifyForeignAction;
use kiseri::query_compiler::{Clause, DefaultQueryCompiler, QueryCompiler};
use kiseri::{CompiledQuery, Error, IsolationLevel, JsonOp, Kiseri, Result, Value, sql};
use kiseri_sqlite::SqliteDialect;

use common::block_on;

struct OwlCompiler;

impl DefaultQueryCompiler for OwlCompiler {
    fn parenthesize_json_reference(&self) -> bool {
        true
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::InsertOrAbortFailRollback
            | Clause::AutoIncrement
            | Clause::Identity
            | Clause::StoredGeneratedColumn
            | Clause::ForeignKeyAction => Err(clause.unsupported_by("Owl DB")),
            _ => Ok(()),
        }
    }
}

/// An adapter with none of the transaction features the flags name.
struct OwlAdapter;

impl DialectAdapter for OwlAdapter {
    fn supports_savepoints(&self) -> bool {
        false
    }

    fn supports_isolation_levels(&self) -> bool {
        false
    }
}

#[derive(Default)]
struct Events(Mutex<Vec<String>>);

impl Events {
    fn push(&self, event: impl Into<String>) {
        self.0.lock().unwrap().push(event.into());
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

struct RecordingDriver(Arc<Events>);

struct RecordingConnection(Arc<Events>);

impl Driver for RecordingDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        let connection = RecordingConnection(Arc::clone(&self.0));
        Box::pin(async move { Ok(Box::new(connection) as Box<dyn DatabaseConnection>) })
    }

    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        drop(connection);
        Box::pin(async { Ok(()) })
    }
}

impl DatabaseConnection for RecordingConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        self.0.push(format!("sql {}", query.sql));
        Box::pin(async { Ok(QueryResult::default()) })
    }

    fn stream_query<'a>(&'a mut self, _: &'a CompiledQuery, _: usize) -> BoxStream<'a, Result<QueryResult>> {
        unreachable!("no test streams")
    }

    fn begin_transaction(&mut self, settings: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        self.0
            .push(format!("begin {:?}", settings.access_mode.map(|mode| mode.to_string())));
        Box::pin(async { Ok(()) })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        self.0.push("commit");
        Box::pin(async { Ok(()) })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        self.0.push("rollback");
        Box::pin(async { Ok(()) })
    }
}

struct OwlDialect(Option<Arc<Events>>);

impl Dialect for OwlDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(OwlCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(OwlAdapter)
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        SqliteDialect::compile_only().create_introspector()
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        match &self.0 {
            Some(events) => Arc::new(RecordingDriver(Arc::clone(events))),
            None => Arc::new(NoDriver),
        }
    }
}

fn owl_db() -> Kiseri {
    Kiseri::new(OwlDialect(None))
}

fn refused(error: Error, clause: Clause) {
    match error {
        Error::UnsupportedClause { clause: named, .. } => assert_eq!(named, clause.name()),
        other => panic!("expected {clause:?} refused, got {other:?}"),
    }
}

#[test]
fn insert_or_abort_fail_and_rollback_are_refused_while_replace_and_ignore_run() {
    type Action = fn(kiseri::query_builder::InsertQueryBuilder) -> kiseri::query_builder::InsertQueryBuilder;
    let db = owl_db();
    let actions: [(&str, Action); 5] = [
        ("abort", |q| q.or_abort()),
        ("fail", |q| q.or_fail()),
        ("ignore", |q| q.or_ignore()),
        ("replace", |q| q.or_replace()),
        ("rollback", |q| q.or_rollback()),
    ];
    for (action, apply) in actions {
        let result = apply(db.insert_into("wizard"))
            .values([("first_name", "Neville".into())])
            .compile();
        match action {
            "ignore" | "replace" => {
                let query = result.unwrap();
                assert_eq!(
                    query.sql,
                    format!(r#"insert or {action} into "wizard" ("first_name") values ($1)"#)
                );
                assert_eq!(query.parameters, vec![Value::from("Neville")]);
            }
            _ => refused(result.unwrap_err(), Clause::InsertOrAbortFailRollback),
        }
    }
}

#[test]
fn an_auto_incrementing_column_is_refused() {
    let error = owl_db()
        .schema()
        .create_table("wizard")
        .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
        .compile()
        .unwrap_err();
    refused(error, Clause::AutoIncrement);
}

#[test]
fn identity_columns_are_refused_in_both_forms() {
    let db = owl_db();
    for always in [true, false] {
        let error = db
            .schema()
            .create_table("wizard")
            .add_column_with("id", "bigint", |col| {
                if always {
                    col.generated_always_as_identity()
                } else {
                    col.generated_by_default_as_identity()
                }
            })
            .compile()
            .unwrap_err();
        refused(error, Clause::Identity);
    }
}

#[test]
fn a_stored_generated_column_is_refused_and_a_virtual_one_runs() {
    let db = owl_db();
    let error = db
        .schema()
        .create_table("artifact")
        .add_column_with("total", "integer", |col| col.generated_always_as(sql::raw("a + b")).stored())
        .compile()
        .unwrap_err();
    refused(error, Clause::StoredGeneratedColumn);

    let query = db
        .schema()
        .create_table("artifact")
        .add_column_with("total", "integer", |col| col.generated_always_as(sql::raw("a + b")))
        .compile()
        .unwrap();
    assert_eq!(
        query.sql,
        r#"create table "artifact" ("total" integer generated always as (a + b))"#
    );
}

#[test]
fn foreign_key_actions_that_change_rows_are_refused_and_restrict_and_no_action_run() {
    let db = owl_db();
    for action in [
        OnModifyForeignAction::Cascade,
        OnModifyForeignAction::SetNull,
        OnModifyForeignAction::SetDefault,
    ] {
        let inline_delete = db
            .schema()
            .create_table("wizard")
            .add_column_with("house_id", "integer", |col| col.references("house.id").on_delete(action))
            .compile();
        refused(inline_delete.unwrap_err(), Clause::ForeignKeyAction);

        let inline_update = db
            .schema()
            .create_table("wizard")
            .add_column_with("house_id", "integer", |col| col.references("house.id").on_update(action))
            .compile();
        refused(inline_update.unwrap_err(), Clause::ForeignKeyAction);

        let constraint = db
            .schema()
            .create_table("wizard")
            .add_column("house_id", "integer")
            .add_foreign_key_constraint_with("wizard_house", ["house_id"], "house", ["id"], |fk| fk.on_delete(action))
            .compile();
        refused(constraint.unwrap_err(), Clause::ForeignKeyAction);

        let alter = db
            .schema()
            .alter_table("wizard")
            .add_foreign_key_constraint("wizard_house", ["house_id"], "house", ["id"])
            .on_update(action)
            .compile();
        refused(alter.unwrap_err(), Clause::ForeignKeyAction);
    }

    let query = db
        .schema()
        .create_table("wizard")
        .add_column_with("house_id", "integer", |col| {
            col.references("house.id")
                .on_delete(OnModifyForeignAction::Restrict)
                .on_update(OnModifyForeignAction::NoAction)
        })
        .compile()
        .unwrap();
    assert_eq!(
        query.sql,
        r#"create table "wizard" ("house_id" integer references "house" ("id") on delete restrict on update no action)"#
    );
}

#[test]
fn a_json_reference_is_parenthesized_by_the_hook() {
    let query = owl_db()
        .select_from("wizard_metadata")
        .select_all()
        .and_where_expr(|eb| eb.cmp(eb.ref_json("profile", JsonOp::Arrow).key("house"), "=", "Gryffindor"))
        .compile()
        .unwrap();
    assert_eq!(query.sql, r#"select * from "wizard_metadata" where ("profile"->'house') = $1"#);
    assert_eq!(query.parameters, vec![Value::from("Gryffindor")]);
}

#[test]
fn a_json_path_and_a_chain_are_parenthesized_too() {
    let db = owl_db();
    let path = db
        .select_from("wizard_metadata")
        .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowTextPath).key("house").as_("house")])
        .compile()
        .unwrap();
    assert_eq!(
        path.sql,
        r#"select ("profile"->>'$."house"') as "house" from "wizard_metadata""#
    );
    let chain = db
        .select_from("wizard_metadata")
        .select_expr(|eb| {
            [eb.ref_json("profile", JsonOp::ArrowText)
                .key("auth")
                .key("roles")
                .as_("roles")]
        })
        .compile()
        .unwrap();
    assert_eq!(
        chain.sql,
        r#"select ("profile"->'auth'->>'roles') as "roles" from "wizard_metadata""#
    );
}

#[test]
fn savepoints_fail_before_any_sql() {
    let events = Arc::new(Events::default());
    let db = Kiseri::new(OwlDialect(Some(Arc::clone(&events))));
    block_on(async {
        let trx = db.start_transaction().execute().await.unwrap();
        for result in [
            trx.savepoint("after_lumos").await,
            trx.rollback_to_savepoint("after_lumos").await,
            trx.release_savepoint("after_lumos").await,
        ] {
            refused(result.unwrap_err(), Clause::Savepoint);
        }
        trx.commit().await.unwrap();
    });
    assert_eq!(events.take(), ["begin None", "commit"]);
}

#[test]
fn an_isolation_level_fails_before_the_transaction_begins() {
    let events = Arc::new(Events::default());
    let db = Kiseri::new(OwlDialect(Some(Arc::clone(&events))));
    block_on(async {
        let controlled = db
            .start_transaction()
            .set_isolation_level(IsolationLevel::Serializable)
            .execute()
            .await;
        refused(controlled.err().unwrap(), Clause::IsolationLevel);

        let closure: std::result::Result<(), Error> = db
            .transaction()
            .set_isolation_level(IsolationLevel::ReadCommitted)
            .execute(async |_| Ok(()))
            .await;
        refused(closure.unwrap_err(), Clause::IsolationLevel);
    });
    assert!(events.take().is_empty());
}

#[test]
fn an_access_mode_still_begins_the_transaction() {
    let events = Arc::new(Events::default());
    let db = Kiseri::new(OwlDialect(Some(Arc::clone(&events))));
    block_on(async {
        db.transaction()
            .set_access_mode(kiseri::AccessMode::ReadOnly)
            .execute(async |trx| trx.select_from("spell").select_all().execute().await.map(drop))
            .await
            .unwrap();
    });
    assert_eq!(
        events.take(),
        [r#"begin Some("read only")"#, r#"sql select * from "spell""#, "commit"]
    );
}

#[test]
fn the_default_adapter_and_compiler_keep_every_feature() {
    struct Plain;
    impl DialectAdapter for Plain {}
    assert!(Plain.supports_savepoints());
    assert!(Plain.supports_isolation_levels());
    assert!(!DefaultQueryCompilerProbe.parenthesize_json_reference());
}

struct DefaultQueryCompilerProbe;

impl DefaultQueryCompiler for DefaultQueryCompilerProbe {}
