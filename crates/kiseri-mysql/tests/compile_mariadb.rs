//! The SQL `MariadbDialect` compiles: the text and the parameters of what MariaDB runs and MySQL
//! does not (`returning` on an insert and a delete, `if exists` on an index), the clauses it
//! refuses (`returning` on an update, a lateral join, a JSON path, `for share`, a JSON operator chain), and the statements it writes
//! as MySQL does. `compile.rs` holds MySQL's side of each.

use kiseri::query_compiler::Clause;
use kiseri::{CompiledQuery, Error, JsonOp, Kiseri, Result, Value};
use kiseri_mysql::{MariadbDialect, MysqlDialect};

fn db() -> Kiseri {
    Kiseri::new(MariadbDialect::compile_only())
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
            assert_eq!(dialect, "MariaDB");
        }
        Err(other) => panic!("unexpected error {other:?}"),
    }
}

#[test]
fn identifiers_take_backticks_and_values_bind_with_question_marks() {
    let (sql, parameters) = sql_of(
        db().select_from("wiz`ard")
            .select(["first`name", "it\"s"])
            .and_where("house_id", "=", 1)
            .and_where("last_name", "=", "Granger")
            .compile(),
    );
    assert_eq!(
        sql,
        "select `first``name`, `it\"s` from `wiz``ard` where `house_id` = ? and `last_name` = ?"
    );
    assert_eq!(parameters, [Value::I64(1), Value::Text("Granger".to_owned())]);
}

#[test]
fn a_text_default_doubles_the_backslash_and_the_quote() {
    let (sql, _) = sql_of(
        db().schema()
            .create_table("spell")
            .add_column_with("incantation", "varchar(64)", |col| col.default_to(r"\'; drop table spell; --"))
            .compile(),
    );
    assert_eq!(
        sql,
        r"create table `spell` (`incantation` varchar(64) default '\\''; drop table spell; --')"
    );
}

#[test]
fn returning_is_written_on_an_insert_and_a_delete() {
    let (sql, parameters) = sql_of(
        db().insert_into("wizard")
            .values([("first_name", "Harry".into()), ("house_id", 1.into())])
            .returning(["id", "first_name"])
            .compile(),
    );
    assert_eq!(
        sql,
        "insert into `wizard` (`first_name`, `house_id`) values (?, ?) returning `id`, `first_name`"
    );
    assert_eq!(parameters, [Value::Text("Harry".to_owned()), Value::I64(1)]);

    let (sql, parameters) = sql_of(
        db().delete_from("wizard")
            .and_where("first_name", "=", "Peter")
            .returning_all()
            .compile(),
    );
    assert_eq!(sql, "delete from `wizard` where `first_name` = ? returning *");
    assert_eq!(parameters, [Value::Text("Peter".to_owned())]);
}

#[test]
fn replace_into_with_returning_compiles() {
    let (sql, _) = sql_of(
        db().replace_into("wizard")
            .values([("id", 15.into()), ("first_name", "Hermione".into())])
            .returning(["id"])
            .compile(),
    );
    assert_eq!(sql, "replace into `wizard` (`id`, `first_name`) values (?, ?) returning `id`");
}

#[test]
fn returning_on_an_update_is_refused() {
    refused(
        db().update_table("wizard")
            .set("first_name", "Harry")
            .returning_all()
            .compile(),
        Clause::UpdateReturning,
    );
}

#[test]
fn an_index_takes_if_exists_and_if_not_exists() {
    let (sql, _) = sql_of(
        db().schema()
            .create_index("wizard_name_index")
            .if_not_exists()
            .on("wizard")
            .column("first_name")
            .compile(),
    );
    assert_eq!(sql, "create index if not exists `wizard_name_index` on `wizard` (`first_name`)");

    let (sql, _) = sql_of(
        db().schema()
            .drop_index("wizard_name_index")
            .if_exists()
            .on("wizard")
            .compile(),
    );
    assert_eq!(sql, "drop index if exists `wizard_name_index` on `wizard`");
}

#[test]
fn the_statements_mariadb_shares_with_mysql_compile_the_same() {
    let (sql, _) = sql_of(db().insert_into("wizard").default_values().compile());
    assert_eq!(sql, "insert into `wizard` () values ()");

    let (sql, _) = sql_of(
        db().select_from("wizard")
            .select_expr(|eb| [eb.cast("id", "text").as_("a")])
            .compile(),
    );
    assert_eq!(sql, "select cast(`id` as char) as `a` from `wizard`");

    let (sql, _) = sql_of(
        db().schema()
            .create_index("wizard_name_index")
            .on("wizard")
            .using("hash")
            .column("first_name")
            .compile(),
    );
    assert_eq!(sql, "create index `wizard_name_index` using hash on `wizard` (`first_name`)");

    let (sql, parameters) = sql_of(
        db().insert_into("wizard")
            .ignore()
            .values([("first_name", "Neville".into()), ("house_id", 3.into())])
            .on_duplicate_key_update("house_id", 4)
            .compile(),
    );
    assert_eq!(
        sql,
        "insert ignore into `wizard` (`first_name`, `house_id`) values (?, ?) on duplicate key update `house_id` = ?"
    );
    assert_eq!(parameters.len(), 3);

    let (sql, _) = sql_of(
        db().select_from("wizard")
            .select_all()
            .for_update()
            .skip_locked()
            .compile(),
    );
    assert_eq!(sql, "select * from `wizard` for update skip locked");
}

#[test]
fn a_lateral_join_is_refused_and_mysql_writes_it() {
    let build = |db: &Kiseri| {
        db.select_from("wizard")
            .inner_join_lateral(
                db.select_from("spell")
                    .select("name")
                    .and_where_ref("spell.wizard_id", "=", "wizard.id")
                    .as_("s"),
                |join| join.on_true(),
            )
            .select(["first_name", "s.name"])
            .compile()
    };
    refused(build(&db()), Clause::LateralJoin);
    let (sql, _) = sql_of(build(&Kiseri::new(MysqlDialect::compile_only())));
    assert_eq!(
        sql,
        "select `first_name`, `s`.`name` from `wizard` inner join lateral (select `name` from `spell` where `spell`.`wizard_id` = `wizard`.`id`) as `s` on true"
    );
}

#[test]
fn a_json_path_is_refused_and_mysql_writes_it() {
    let build = |db: &Kiseri| {
        db.select_from("wizard_metadata")
            .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowTextPath).key("house").as_("house")])
            .compile()
    };
    refused(build(&db()), Clause::JsonPath);
    let (sql, _) = sql_of(build(&Kiseri::new(MysqlDialect::compile_only())));
    assert_eq!(sql, r#"select `profile`->>'$."house"' as `house` from `wizard_metadata`"#);
}

#[test]
fn for_share_is_refused_and_mysql_writes_it() {
    let build = |db: &Kiseri| db.select_from("wizard").select_all().for_share().compile();
    refused(build(&db()), Clause::ForShare);
    let (sql, _) = sql_of(build(&Kiseri::new(MysqlDialect::compile_only())));
    assert_eq!(sql, "select * from `wizard` for share");
}

#[test]
fn a_json_operator_chain_is_refused_and_mysql_writes_it() {
    let build = |db: &Kiseri| {
        db.select_from("wizard_metadata")
            .select_expr(|eb| {
                [eb.ref_json("profile", JsonOp::ArrowText)
                    .key("house")
                    .key("name")
                    .as_("house")]
            })
            .compile()
    };
    refused(build(&db()), Clause::JsonOperatorChain);
    let (sql, parameters) = sql_of(build(&Kiseri::new(MysqlDialect::compile_only())));
    assert_eq!(sql, "select `profile`->'house'->>'name' as `house` from `wizard_metadata`");
    assert!(parameters.is_empty());
}

#[test]
fn every_clause_mariadb_cannot_run_is_refused() {
    let db = db();
    refused(
        db.insert_into("house")
            .values([("name", "Gryffindor".into())])
            .on_conflict(|oc| oc.column("name").do_nothing())
            .compile(),
        Clause::OnConflict,
    );
    refused(
        db.select_from("wizard")
            .full_join("house", "house.id", "wizard.house_id")
            .select_all()
            .compile(),
        Clause::FullJoin,
    );
    refused(
        db.select_from("wizard")
            .select_expr(|eb| [eb.fn_().count("id").filter_where("house_id", "=", 1).as_("n")])
            .compile(),
        Clause::FilterWhere,
    );
    refused(
        db.with_materialized("g", db.select_from("wizard").select("id"))
            .select_from("g")
            .select_all()
            .compile(),
        Clause::MaterializedCte,
    );
    refused(
        db.update_table("wizard")
            .from("house")
            .set_expr("house_id", |eb| eb.ref_("house.id"))
            .compile(),
        Clause::UpdateFrom,
    );
    refused(
        db.with("one", db.select_from("wizard").select("id").limit(1))
            .insert_into("alumnus")
            .values([("first_name", "Cedric".into())])
            .compile(),
        Clause::WithBeforeInsert,
    );
    refused(
        db.select_from("wizard").select_all().for_no_key_update().compile(),
        Clause::KeyRowLock,
    );
    refused(
        db.select_from("wizard")
            .select_all()
            .for_share()
            .skip_locked()
            .compile(),
        Clause::ForShare,
    );
    refused(
        db.select_from("wizard").select_all().offset(10).compile(),
        Clause::OffsetWithoutLimit,
    );
}

#[test]
fn a_multi_table_update_and_delete_compile() {
    let (sql, parameters) = sql_of(
        db().update_table(["wizard", "house"])
            .set("wizard.year", 7)
            .set("house.founder", "Godric Gryffindor")
            .and_where_ref("wizard.house_id", "=", "house.id")
            .compile(),
    );
    assert_eq!(
        sql,
        "update `wizard`, `house` set `wizard`.`year` = ?, `house`.`founder` = ? where `wizard`.`house_id` = `house`.`id`"
    );
    assert_eq!(parameters, [Value::I64(7), Value::Text("Godric Gryffindor".to_owned())]);

    let (sql, parameters) = sql_of(
        db().delete_from(["wizard", "house"])
            .using("wizard")
            .inner_join("house", "house.id", "wizard.house_id")
            .and_where("house.name", "=", "Slytherin")
            .compile(),
    );
    assert_eq!(
        sql,
        "delete from `wizard`, `house` using `wizard` inner join `house` on `house`.`id` = `wizard`.`house_id` where `house`.`name` = ?"
    );
    assert_eq!(parameters, [Value::Text("Slytherin".to_owned())]);
}

#[test]
fn explain_writes_its_options_and_format_bare() {
    let (sql, _) = sql_of(
        db().select_from("wizard")
            .select("id")
            .explain(Some(kiseri::ExplainFormat::Json), None)
            .compile(),
    );
    assert_eq!(sql, "explain format=json select `id` from `wizard`");
    let (sql, _) = sql_of(
        db().delete_from("wizard")
            .explain(Some(kiseri::ExplainFormat::Tree), Some(kiseri::sql::raw("analyze")))
            .compile(),
    );
    assert_eq!(sql, "explain analyze format=tree delete from `wizard`");
}

#[test]
fn modify_end_adds_sql_after_the_statement() {
    let (sql, _) = sql_of(
        db().select_from("wizard")
            .select("id")
            .modify_end(kiseri::sql::raw("for update"))
            .compile(),
    );
    assert_eq!(sql, "select `id` from `wizard` for update");
}
