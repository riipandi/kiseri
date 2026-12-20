//! The SQL `MysqlDialect` compiles: the text and the parameters of each statement shape that is
//! specific to MySQL, and the clauses it refuses. The shared builder cases run in `kiseri`'s own
//! tests over a compile-only MySQL; this file proves the dialect of this crate agrees with it.

use kiseri::query_compiler::Clause;
use kiseri::{CompiledQuery, Error, JsonOp, Kiseri, Result, Value};
use kiseri_mysql::MysqlDialect;

fn db() -> Kiseri {
    Kiseri::new(MysqlDialect::compile_only())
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
            assert_eq!(dialect, "MySQL");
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
fn a_json_path_member_is_escaped_for_the_path_and_for_the_literal() {
    let (sql, _) = sql_of(
        db().select_from("wizard_metadata")
            .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowPath).key(r#"a\b'c"d"#).as_("x")])
            .compile(),
    );
    assert_eq!(sql, r#"select `profile`->'$."a\\\\b''c\\"d"' as `x` from `wizard_metadata`"#);
}

#[test]
fn a_cast_to_text_is_a_cast_to_char() {
    let (sql, _) = sql_of(
        db().select_from("wizard")
            .select_expr(|eb| [eb.cast("id", "text").as_("a")])
            .compile(),
    );
    assert_eq!(sql, "select cast(`id` as char) as `a` from `wizard`");
}

#[test]
fn an_insert_with_no_columns_writes_empty_parentheses() {
    let (sql, _) = sql_of(db().insert_into("wizard").default_values().compile());
    assert_eq!(sql, "insert into `wizard` () values ()");
}

#[test]
fn create_index_writes_the_method_before_the_table() {
    let (sql, _) = sql_of(
        db().schema()
            .create_index("wizard_name_index")
            .on("wizard")
            .using("hash")
            .unique()
            .columns(["first_name", "last_name"])
            .compile(),
    );
    assert_eq!(
        sql,
        "create unique index `wizard_name_index` using hash on `wizard` (`first_name`, `last_name`)"
    );
}

#[test]
fn the_mysql_write_path_compiles() {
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
        db().update_table("wizard")
            .set("first_name", "Harry")
            .order_by("first_name")
            .limit(2)
            .compile(),
    );
    assert_eq!(sql, "update `wizard` set `first_name` = ? order by `first_name` limit ?");

    let (sql, _) = sql_of(db().delete_from("wizard").order_by("id").limit(1).compile());
    assert_eq!(sql, "delete from `wizard` order by `id` limit ?");

    let (sql, _) = sql_of(
        db().schema()
            .alter_table("wizard")
            .modify_column_with("first_name", "varchar(255)", |col| col.not_null())
            .compile(),
    );
    assert_eq!(sql, "alter table `wizard` modify column `first_name` varchar(255) not null");

    let (sql, _) = sql_of(
        db().schema()
            .alter_table("wizard")
            .add_index("wizard_house_index")
            .column("house_id")
            .compile(),
    );
    assert_eq!(sql, "alter table `wizard` add index `wizard_house_index` (`house_id`)");

    let (sql, _) = sql_of(
        db().schema()
            .create_table("owl")
            .add_column_with("age", "integer", |col| col.unsigned().not_null())
            .compile(),
    );
    assert_eq!(sql, "create table `owl` (`age` integer unsigned not null)");
}

#[test]
fn replace_into_and_a_skip_locked_lock_compile() {
    let (sql, _) = sql_of(
        db().replace_into("wizard")
            .values([("id", 15.into()), ("first_name", "Hermione".into())])
            .compile(),
    );
    assert_eq!(sql, "replace into `wizard` (`id`, `first_name`) values (?, ?)");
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
fn every_clause_mysql_cannot_run_is_refused() {
    let db = db();
    let insert = || db.insert_into("wizard").values([("first_name", "Harry".into())]);

    refused(insert().returning_all().compile(), Clause::InsertReturning);
    refused(
        db.update_table("wizard")
            .set("first_name", "Harry")
            .returning_all()
            .compile(),
        Clause::UpdateReturning,
    );
    refused(db.delete_from("wizard").returning_all().compile(), Clause::DeleteReturning);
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
        db.select_from("wizard")
            .select("first_name")
            .distinct_on(["house_id"])
            .compile(),
        Clause::DistinctOn,
    );
    refused(insert().or_ignore().compile(), Clause::InsertOrAction);
    refused(
        db.update_table("wizard")
            .from("house")
            .set_expr("house_id", |eb| eb.ref_("house.id"))
            .compile(),
        Clause::UpdateFrom,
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
            .create_index("wizard_name_index")
            .if_not_exists()
            .on("wizard")
            .column("first_name")
            .compile(),
        Clause::CreateIndexIfNotExists,
    );
    refused(
        db.schema()
            .drop_index("wizard_name_index")
            .if_exists()
            .on("wizard")
            .compile(),
        Clause::DropIndexIfExists,
    );
    refused(
        db.schema()
            .create_index("wizard_name_index")
            .on("wizard")
            .column("first_name")
            .and_where("house_id", "=", 1)
            .compile(),
        Clause::PartialIndex,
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
        db.select_from("wizard").select_all().for_key_share().compile(),
        Clause::KeyRowLock,
    );
    refused(
        db.select_from("wizard").select_all().offset(10).compile(),
        Clause::OffsetWithoutLimit,
    );
}

#[test]
fn a_with_clause_inside_the_select_of_an_insert_is_accepted() {
    let db = db();
    let (sql, _) = sql_of(
        db.insert_into("alumnus")
            .columns("first_name")
            .expression(
                db.with("gryffindors", db.select_from("wizard").select("first_name"))
                    .select_from("gryffindors")
                    .select("first_name"),
            )
            .compile(),
    );
    assert_eq!(
        sql,
        "insert into `alumnus` (`first_name`) with `gryffindors` as (select `first_name` from `wizard`) select `first_name` from `gryffindors`"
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
