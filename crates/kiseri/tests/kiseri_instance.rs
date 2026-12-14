//! The `Kiseri` instance over both dialects: what it compiles and what it is, across threads.

use kiseri::dialect::postgres::PostgresDialect;
use kiseri::query_builder::{DeleteQueryBuilder, InsertQueryBuilder, SelectQueryBuilder, UpdateQueryBuilder};
use kiseri::{Error, Kiseri, Result};
use kiseri_sqlite::SqliteDialect;

fn both() -> [Kiseri; 2] {
    [
        Kiseri::new(PostgresDialect::compile_only()),
        Kiseri::new(SqliteDialect::compile_only()),
    ]
}

#[test]
fn handles_cross_threads() {
    fn send_sync<T: Send + Sync>() {}
    fn clone<T: Clone>() {}
    send_sync::<Kiseri>();
    send_sync::<SelectQueryBuilder>();
    send_sync::<InsertQueryBuilder>();
    send_sync::<UpdateQueryBuilder>();
    send_sync::<DeleteQueryBuilder>();
    clone::<Kiseri>();
}

#[test]
fn delete_from_compiles() -> Result<()> {
    for db in both() {
        assert_eq!(db.delete_from("wizard").compile()?.sql, r#"delete from "wizard""#);
    }
    Ok(())
}

#[test]
fn select_from_with_schema_and_alias() -> Result<()> {
    for db in both() {
        let sql = db.select_from("hogwarts.wizard as w").select_all().compile()?.sql;
        assert_eq!(sql, r#"select * from "hogwarts"."wizard" as "w""#);
    }
    Ok(())
}

#[test]
fn select_without_selection_is_an_error() {
    for db in both() {
        assert!(matches!(
            db.select_from("wizard").compile(),
            Err(Error::EmptySelection { table }) if table == "wizard"
        ));
    }
}

#[test]
fn empty_insert_and_update_are_errors() {
    for db in both() {
        assert!(matches!(
            db.insert_into("wizard").compile(),
            Err(Error::EmptyInsert { table }) if table == "wizard"
        ));
        assert!(matches!(
            db.update_table("wizard").compile(),
            Err(Error::EmptyUpdate { table }) if table == "wizard"
        ));
    }
}

#[test]
fn a_parse_error_is_returned_by_compile() {
    let invalid =
        |result: Result<_>| matches!(result, Err(Error::InvalidReference { reference }) if reference == "a.b.c");
    for db in both() {
        assert!(invalid(db.select_from("a.b.c").select_all().compile()));
        assert!(invalid(db.insert_into("a.b.c").compile()));
        assert!(invalid(db.update_table("a.b.c").compile()));
        assert!(invalid(db.delete_from("a.b.c").compile()));
    }
}

#[test]
fn a_clone_compiles_the_same_query() -> Result<()> {
    let db = Kiseri::new(PostgresDialect::compile_only());
    let query = db.select_from("spell").select_all();
    assert_eq!(query.clone().compile()?.sql, query.compile()?.sql);
    assert_eq!(db.clone().delete_from("spell").compile()?.sql, r#"delete from "spell""#);
    Ok(())
}
