//! The SQL `DuckdbDialect` compiles: the text and the parameters of each builder form DuckDB runs,
//! and the clauses it refuses. DuckDB reads the default text (`"` identifiers, `$n` placeholders);
//! what differs is in the refusals and the parenthesized JSON reference.

use kiseri::operation_node::OnModifyForeignAction;
use kiseri::query_compiler::Clause;
use kiseri::{CompiledQuery, Error, ExplainFormat, JsonOp, Kiseri, Result, Value, sql};
use kiseri_duckdb::DuckdbDialect;

fn db() -> Kiseri {
    Kiseri::new(DuckdbDialect::compile_only())
}

fn sql_of(query: Result<CompiledQuery>) -> (String, Vec<Value>) {
    let query = query.unwrap();
    (query.sql, query.parameters)
}

fn refused(query: Result<CompiledQuery>, clause: Clause) {
    match query {
        Ok(query) => panic!("compiled {:?}, expected a refusal of {}", query.sql, clause.name()),
        Err(Error::UnsupportedClause { clause: name, dialect }) => {
            assert_eq!(name, clause.name());
            assert_eq!(dialect, "DuckDB");
        }
        Err(other) => panic!("unexpected error {other:?}"),
    }
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

#[test]
fn identifiers_take_double_quotes_and_values_bind_with_numbered_placeholders() {
    let (sql, parameters) = sql_of(
        db().select_from("wiz\"ard")
            .select(["first\"name", "it's"])
            .and_where("house_id", "=", 1)
            .and_where("last_name", "=", "Granger")
            .limit(5)
            .offset(10)
            .compile(),
    );
    assert_eq!(
        sql,
        r#"select "first""name", "it's" from "wiz""ard" where "house_id" = $1 and "last_name" = $2 limit $3 offset $4"#
    );
    assert_eq!(parameters, [Value::I64(1), text("Granger"), Value::I64(5), Value::I64(10)]);
}

#[test]
fn a_text_default_doubles_the_quote_and_keeps_the_backslash() {
    let (sql, _) = sql_of(
        db().schema()
            .create_table("spell")
            .add_column_with("incantation", "varchar(64)", |col| col.default_to(r"\'; drop table spell; --"))
            .compile(),
    );
    assert_eq!(
        sql,
        r#"create table "spell" ("incantation" varchar(64) default '\''; drop table spell; --')"#
    );
}

#[test]
fn an_offset_runs_without_a_limit_and_a_table_wildcard_is_a_function_argument() {
    let (sql, _) = sql_of(db().select_from("wizard").select_all().offset(2).compile());
    assert_eq!(sql, r#"select * from "wizard" offset $1"#);
    let (sql, _) = sql_of(
        db().select_from("wizard")
            .select_expr(|eb| [eb.fn_().count_all_from("wizard").as_("n")])
            .compile(),
    );
    assert_eq!(sql, r#"select count("wizard".*) as "n" from "wizard""#);
}

#[test]
fn returning_runs_on_insert_update_and_delete() {
    let db = db();
    let (sql, parameters) = sql_of(
        db.insert_into("wizard")
            .values([("first_name", "Luna".into()), ("last_name", "Lovegood".into())])
            .returning("id")
            .compile(),
    );
    assert_eq!(
        sql,
        r#"insert into "wizard" ("first_name", "last_name") values ($1, $2) returning "id""#
    );
    assert_eq!(parameters, [text("Luna"), text("Lovegood")]);
    let (sql, _) = sql_of(
        db.update_table("wizard")
            .set("house_id", 4)
            .and_where("first_name", "=", "Luna")
            .returning_all()
            .compile(),
    );
    assert_eq!(
        sql,
        r#"update "wizard" set "house_id" = $1 where "first_name" = $2 returning *"#
    );
    let (sql, _) = sql_of(
        db.delete_from("wizard")
            .and_where("id", "=", 7)
            .returning("id")
            .compile(),
    );
    assert_eq!(sql, r#"delete from "wizard" where "id" = $1 returning "id""#);
}

#[test]
fn on_conflict_insert_or_replace_and_insert_or_ignore_run() {
    let db = db();
    let (sql, parameters) = sql_of(
        db.insert_into("house")
            .values([("name", "Ravenclaw".into()), ("founder", "Rowena".into())])
            .on_conflict(|oc| oc.column("name").do_update_set().set("founder", "Rowena Ravenclaw"))
            .compile(),
    );
    assert_eq!(
        sql,
        r#"insert into "house" ("name", "founder") values ($1, $2) on conflict ("name") do update set "founder" = $3"#
    );
    assert_eq!(parameters.len(), 3);
    let (sql, _) = sql_of(
        db.insert_into("house")
            .values([("name", "Slytherin".into())])
            .on_conflict(|oc| oc.column("name").do_nothing())
            .compile(),
    );
    assert_eq!(
        sql,
        r#"insert into "house" ("name") values ($1) on conflict ("name") do nothing"#
    );
    let (sql, _) = sql_of(
        db.insert_into("house")
            .or_replace()
            .values([("name", "Hufflepuff".into())])
            .compile(),
    );
    assert_eq!(sql, r#"insert or replace into "house" ("name") values ($1)"#);
    let (sql, _) = sql_of(
        db.insert_into("house")
            .or_ignore()
            .values([("name", "Hufflepuff".into())])
            .compile(),
    );
    assert_eq!(sql, r#"insert or ignore into "house" ("name") values ($1)"#);
    let (sql, _) = sql_of(db.insert_into("house").default_values().compile());
    assert_eq!(sql, r#"insert into "house" default values"#);
}

#[test]
fn the_postgres_shaped_forms_run() {
    let db = db();
    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select("first_name")
            .distinct_on(["house_id"])
            .compile(),
    );
    assert_eq!(sql, r#"select distinct on ("house_id") "first_name" from "wizard""#);

    let (sql, _) = sql_of(
        db.select_from("wizard")
            .full_join("house", "house.id", "wizard.house_id")
            .select_all()
            .compile(),
    );
    assert_eq!(
        sql,
        r#"select * from "wizard" full join "house" on "house"."id" = "wizard"."house_id""#
    );

    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select_expr(|eb| [eb.fn_().count("id").filter_where("house_id", "=", 1).as_("n")])
            .compile(),
    );
    assert_eq!(sql, r#"select count("id") filter(where "house_id" = $1) as "n" from "wizard""#);

    let (sql, _) = sql_of(
        db.with_materialized("g", db.select_from("wizard").select("id"))
            .select_from("g")
            .select_all()
            .compile(),
    );
    assert_eq!(sql, r#"with "g" as materialized (select "id" from "wizard") select * from "g""#);

    let (sql, _) = sql_of(
        db.update_table("wizard")
            .from("house")
            .set_expr("house_id", |eb| eb.ref_("house.id"))
            .and_where_ref("house.name", "=", "wizard.house_name")
            .compile(),
    );
    assert_eq!(
        sql,
        r#"update "wizard" set "house_id" = "house"."id" from "house" where "house"."name" = "wizard"."house_name""#
    );

    let (sql, _) = sql_of(
        db.delete_from("wizard")
            .using("house")
            .and_where_ref("house.id", "=", "wizard.house_id")
            .compile(),
    );
    assert_eq!(
        sql,
        r#"delete from "wizard" using "house" where "house"."id" = "wizard"."house_id""#
    );

    let (sql, _) = sql_of(
        db.merge_into("wizard")
            .using("owl", "owl.wizard_id", "wizard.id")
            .when_matched()
            .then_delete()
            .compile(),
    );
    assert_eq!(
        sql,
        r#"merge into "wizard" using "owl" on "owl"."wizard_id" = "wizard"."id" when matched then delete"#
    );
}

#[test]
fn a_json_reference_is_written_in_parentheses() {
    let db = db();
    let (sql, parameters) = sql_of(
        db.select_from("wizard_metadata")
            .select_all()
            .and_where_expr(|eb| eb.cmp(eb.ref_json("profile", JsonOp::Arrow).key("house"), "=", "Gryffindor"))
            .compile(),
    );
    assert_eq!(sql, r#"select * from "wizard_metadata" where ("profile"->'house') = $1"#);
    assert_eq!(parameters, [text("Gryffindor")]);

    let (sql, _) = sql_of(
        db.select_from("wizard_metadata")
            .select_expr(|eb| {
                [eb.ref_json("profile", JsonOp::ArrowTextPath)
                    .key("auth")
                    .key("roles")
                    .as_("roles")]
            })
            .compile(),
    );
    assert_eq!(
        sql,
        r#"select ("profile"->>'$."auth"."roles"') as "roles" from "wizard_metadata""#
    );

    let (sql, _) = sql_of(
        db.select_from("wizard_metadata")
            .select_expr(|eb| {
                [eb.ref_json("profile", JsonOp::ArrowText)
                    .key("auth")
                    .key("roles")
                    .as_("roles")]
            })
            .compile(),
    );
    assert_eq!(sql, r#"select ("profile"->'auth'->>'roles') as "roles" from "wizard_metadata""#);
}

#[test]
fn ddl_runs_with_a_sequence_key_and_restrict_foreign_keys() {
    let db = db();
    let (sql, _) = sql_of(
        db.schema()
            .create_table("wizard")
            .add_column_with("id", "bigint", |col| {
                col.primary_key().default_to(sql::raw("nextval('wizard_id')"))
            })
            .add_column_with("house_id", "integer", |col| {
                col.references("house.id")
                    .on_delete(OnModifyForeignAction::Restrict)
                    .on_update(OnModifyForeignAction::NoAction)
            })
            .add_column_with("name", "varchar(255)", |col| col.not_null().unique())
            .add_column_with("initials", "varchar(8)", |col| {
                col.generated_always_as(sql::raw("left(name, 2)"))
            })
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            r#"create table "wizard" ("id" bigint default nextval('wizard_id') primary key, "#,
            r#""house_id" integer references "house" ("id") on delete restrict on update no action, "#,
            r#""name" varchar(255) not null unique, "initials" varchar(8) generated always as (left(name, 2)))"#
        )
    );

    let (sql, _) = sql_of(
        db.schema()
            .create_index("wizard_name_index")
            .unique()
            .on("wizard")
            .column("name")
            .compile(),
    );
    assert_eq!(sql, r#"create unique index "wizard_name_index" on "wizard" ("name")"#);

    let (sql, _) = sql_of(
        db.schema()
            .create_index("wizard_name_index")
            .if_not_exists()
            .on("wizard")
            .using("art")
            .column("name")
            .compile(),
    );
    assert_eq!(
        sql,
        r#"create index if not exists "wizard_name_index" on "wizard" using art ("name")"#
    );
    let (sql, _) = sql_of(db.schema().drop_index("wizard_name_index").if_exists().compile());
    assert_eq!(sql, r#"drop index if exists "wizard_name_index""#);
    let (sql, _) = sql_of(
        db.schema()
            .alter_table("wizard")
            .add_column_with("note", "text", |col| col.default_to("none"))
            .compile(),
    );
    assert_eq!(sql, r#"alter table "wizard" add column "note" text default 'none'"#);
}

#[test]
fn explain_runs_with_a_format_and_options() {
    let db = db();
    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select_all()
            .explain(Some(ExplainFormat::Json), Some(sql::raw("analyze")))
            .compile(),
    );
    assert_eq!(sql, r#"explain (analyze, format json) select * from "wizard""#);
}

#[test]
fn row_locks_are_refused() {
    let db = db();
    let select = || db.select_from("wizard").select_all();
    refused(select().for_update().compile(), Clause::RowLock);
    refused(select().for_update().skip_locked().compile(), Clause::RowLock);
    refused(select().for_share().compile(), Clause::RowLock);
    refused(select().for_no_key_update().compile(), Clause::RowLock);
}

#[test]
fn every_clause_duckdb_cannot_run_is_refused() {
    let db = db();
    let insert = || db.insert_into("wizard").values([("first_name", "Harry".into())]);

    refused(
        db.select_from("wizard")
            .select("first_name")
            .and_where_expr(|eb| eb.between_symmetric("house_id", 4, 2))
            .compile(),
        Clause::BetweenSymmetric,
    );
    refused(
        db.insert_into("house")
            .values([("name", "Gryffindor".into())])
            .on_conflict(|oc| oc.constraint("house_name_key").do_nothing())
            .compile(),
        Clause::OnConstraint,
    );
    refused(
        db.replace_into("wizard").values([("id", 15.into())]).compile(),
        Clause::ReplaceInto,
    );
    refused(insert().ignore().compile(), Clause::InsertIgnore);
    refused(
        insert().on_duplicate_key_update("house_id", 4).compile(),
        Clause::OnDuplicateKeyUpdate,
    );
    refused(insert().or_abort().compile(), Clause::InsertOrAbortFailRollback);
    refused(insert().or_fail().compile(), Clause::InsertOrAbortFailRollback);
    refused(insert().or_rollback().compile(), Clause::InsertOrAbortFailRollback);
    refused(
        db.update_table("wizard").set("first_name", "Harry").limit(2).compile(),
        Clause::UpdateOrderByLimit,
    );
    refused(db.delete_from("wizard").order_by("id").compile(), Clause::DeleteOrderByLimit);
    refused(
        db.update_table(["wizard", "spell"])
            .set("wizard.first_name", "Neville")
            .and_where_ref("wizard.id", "=", "spell.wizard_id")
            .compile(),
        Clause::MultiTableUpdate,
    );
    refused(
        db.delete_from(["wizard", "spell"])
            .using("wizard")
            .inner_join("spell", "spell.wizard_id", "wizard.id")
            .compile(),
        Clause::MultiTableDelete,
    );
    refused(
        db.schema()
            .alter_table("wizard")
            .modify_column_with("first_name", "varchar(255)", |col| col.not_null())
            .compile(),
        Clause::ModifyColumn,
    );
    refused(
        db.schema()
            .alter_table("wizard")
            .add_index("wizard_house_index")
            .column("house_id")
            .compile(),
        Clause::AddIndex,
    );
    refused(
        db.schema()
            .create_table("owl")
            .add_column_with("age", "integer", |col| col.unsigned())
            .compile(),
        Clause::Unsigned,
    );
    refused(
        db.schema()
            .create_table("owl")
            .add_column("id", "integer")
            .add_unique_constraint_with("owl_id", ["id"], |c| c.deferrable())
            .compile(),
        Clause::Deferrable,
    );
    refused(
        db.schema()
            .create_index("wizard_first_name_index")
            .on("wizard")
            .column("first_name")
            .and_where("first_name", "=", "Harry")
            .compile(),
        Clause::PartialIndex,
    );
}

#[test]
fn auto_increment_identity_stored_and_foreign_key_actions_are_refused() {
    let db = db();
    refused(
        db.schema()
            .create_table("wizard")
            .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
            .compile(),
        Clause::AutoIncrement,
    );
    refused(
        db.schema()
            .create_table("wizard")
            .add_column_with("id", "bigint", |col| col.generated_always_as_identity())
            .compile(),
        Clause::Identity,
    );
    refused(
        db.schema()
            .create_table("wizard")
            .add_column_with("id", "bigint", |col| col.generated_by_default_as_identity())
            .compile(),
        Clause::Identity,
    );
    refused(
        db.schema()
            .create_table("artifact")
            .add_column_with("total", "integer", |col| col.generated_always_as(sql::raw("a + b")).stored())
            .compile(),
        Clause::StoredGeneratedColumn,
    );
    for action in [
        OnModifyForeignAction::Cascade,
        OnModifyForeignAction::SetNull,
        OnModifyForeignAction::SetDefault,
    ] {
        refused(
            db.schema()
                .create_table("wizard")
                .add_column_with("house_id", "integer", |col| col.references("house.id").on_delete(action))
                .compile(),
            Clause::ForeignKeyAction,
        );
        refused(
            db.schema()
                .create_table("wizard")
                .add_column("house_id", "integer")
                .add_foreign_key_constraint_with("wizard_house", ["house_id"], "house", ["id"], |fk| {
                    fk.on_update(action)
                })
                .compile(),
            Clause::ForeignKeyAction,
        );
    }
}
