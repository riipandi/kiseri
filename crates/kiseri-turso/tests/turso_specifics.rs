//! What Turso does its own way: the error kinds read from messages, the second-statement check, a
//! trigger body, and a file that outlives its driver. The shared suite covers the rest.

mod common;

use std::sync::Arc;

use kiseri::{DatabaseError, DatabaseErrorKind, Error, Kiseri, sql};
use kiseri_sqlite::SqliteDialect;
use kiseri_turso::TursoDriver;

use common::{block_on, seeded};

fn database_error(error: Error) -> Arc<dyn DatabaseError> {
    match error {
        Error::Database(error) => error,
        other => panic!("expected a database error, found {other:?}"),
    }
}

fn count(db: &Kiseri, table: &str) -> usize {
    block_on(db.select_from(table).select("id").execute()).unwrap().len()
}

#[test]
fn constraint_errors_carry_a_kind_and_names_but_no_code() {
    let (_driver, db) = seeded();
    let duplicate_house = block_on(
        db.insert_into("house")
            .values([("id", 9.into()), ("name", "Gryffindor".into())])
            .execute(),
    );
    let error = database_error(duplicate_house.unwrap_err());
    assert_eq!(error.kind(), DatabaseErrorKind::UniqueViolation);
    assert_eq!(error.code(), None);
    assert_eq!(error.table(), Some("house"));

    let duplicate_key = block_on(
        db.insert_into("house")
            .values([("id", 1.into()), ("name", "Beauxbatons".into())])
            .execute(),
    );
    assert_eq!(
        database_error(duplicate_key.unwrap_err()).kind(),
        DatabaseErrorKind::UniqueViolation
    );

    let nameless = block_on(db.insert_into("house").values([("id", 9.into())]).execute());
    let error = database_error(nameless.unwrap_err());
    assert_eq!(error.kind(), DatabaseErrorKind::NotNullViolation);
    assert_eq!(error.table(), Some("house"));

    let orphan = block_on(
        db.insert_into("wizard")
            .values([
                ("first_name", "Viktor".into()),
                ("last_name", "Krum".into()),
                ("house_id", 99.into()),
            ])
            .execute(),
    );
    assert_eq!(
        database_error(orphan.unwrap_err()).kind(),
        DatabaseErrorKind::ForeignKeyViolation
    );

    let impossible_year = block_on(
        db.insert_into("wizard")
            .values([
                ("first_name", "Fleur".into()),
                ("last_name", "Delacour".into()),
                ("year", 0.into()),
            ])
            .execute(),
    );
    assert_eq!(
        database_error(impossible_year.unwrap_err()).kind(),
        DatabaseErrorKind::CheckViolation
    );

    let missing = block_on(db.select_from("owl").select_all().execute());
    let error = database_error(missing.unwrap_err());
    assert_eq!(error.kind(), DatabaseErrorKind::Other);
    assert_eq!(error.code(), None);
    assert!(error.message().contains("no such table"), "{}", error.message());
}

#[test]
fn a_trigger_can_end_a_statement_with_a_raised_error() {
    let (driver, db) = seeded();
    block_on(common::run(
        &driver,
        &["create trigger no_squibs before insert on wizard when new.year is null begin select raise(abort, 'a wizard needs a year'); end"],
    ))
    .unwrap();
    let failed = block_on(
        db.insert_into("wizard")
            .values([("first_name", "Argus".into()), ("last_name", "Filch".into())])
            .execute(),
    );
    let error = database_error(failed.unwrap_err());
    assert_eq!(error.kind(), DatabaseErrorKind::Other);
    assert!(error.message().contains("a wizard needs a year"), "{}", error.message());
}

#[test]
fn a_second_statement_is_refused_and_does_not_run() {
    let (_driver, db) = seeded();
    for text in [
        "select 1; drop table spell",
        "select 1;drop table spell",
        "select 1; -- note\n drop table spell",
        "delete from spell where id = 99; delete from spell",
    ] {
        let sql_text: &'static str = text;
        let error = block_on(sql::raw(sql_text).execute(&db)).unwrap_err();
        assert!(matches!(error, Error::Driver(_)), "{error:?}");
        assert_eq!(error.to_string(), "driver error: Multiple statements provided", "{text}");
    }
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn a_second_statement_is_refused_in_a_stream_too() {
    use std::future::poll_fn;
    let (driver, _db) = seeded();
    block_on(async {
        let mut connection = kiseri::driver::Driver::acquire_connection(&driver).await.unwrap();
        let query = common::raw("select 1; drop table spell");
        let mut stream = connection.stream_query(&query, 10);
        let first = poll_fn(|cx| stream.as_mut().poll_next(cx)).await.unwrap();
        assert!(matches!(first, Err(Error::Driver(_))));
    });
}

#[test]
fn semicolons_in_strings_comments_and_a_trailing_semicolon_are_one_statement() {
    let (_driver, db) = seeded();
    let rows = block_on(sql::raw("select 'a; select b' as x -- ; drop table spell\n;").execute(&db)).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(count(&db, "spell"), 3);
}

#[test]
fn a_trigger_body_with_semicolons_is_one_statement_and_fires() {
    let (driver, db) = seeded();
    block_on(common::run(
        &driver,
        &[
            "create table owl_post (note text)",
            "create trigger new_wizard after insert on wizard begin \
                insert into owl_post (note) values ('welcome ' || new.first_name); \
                insert into owl_post (note) values (case when new.year is null then 'unsorted' else 'sorted' end); \
            end;",
        ],
    ))
    .unwrap();
    block_on(
        db.insert_into("wizard")
            .values([
                ("first_name", "Neville".into()),
                ("last_name", "Longbottom".into()),
                ("year", 5.into()),
            ])
            .execute(),
    )
    .unwrap();
    let notes = block_on(db.select_from("owl_post").select("note").execute()).unwrap();
    let notes: Vec<String> = notes.iter().map(|row| row.get::<String>("note").unwrap()).collect();
    assert_eq!(notes, ["welcome Neville", "sorted"]);
}

#[test]
fn a_transaction_that_turso_ends_on_its_own_is_aborted() {
    let (driver, db) = seeded();
    block_on(common::run(
        &driver,
        &["create table owl (name text primary key on conflict rollback)"],
    ))
    .unwrap();
    block_on(db.insert_into("owl").values([("name", "Hedwig".into())]).execute()).unwrap();

    let trx = block_on(db.start_transaction().execute()).unwrap();
    block_on(trx.insert_into("spell").values([("name", "Lumos".into())]).execute()).unwrap();
    let failed = block_on(trx.insert_into("owl").values([("name", "Hedwig".into())]).execute());
    assert!(matches!(failed, Err(Error::Database(_))), "{failed:?}");
    assert!(trx.is_rolled_back());
    assert!(matches!(block_on(trx.commit()), Err(Error::TransactionAborted)));
    assert_eq!(count(&db, "spell"), 3, "the first insert went with the transaction");
}

#[test]
fn a_file_database_keeps_its_rows_after_the_driver_is_gone() {
    let directory = std::env::temp_dir().join(format!("kiseri-turso-reopen-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("hogwarts.db");
    {
        let driver = block_on(TursoDriver::open(&path)).unwrap();
        let db = Kiseri::new(SqliteDialect::new(driver));
        block_on(sql::raw("create table house (id integer primary key, name text)").execute(&db)).unwrap();
        block_on(
            db.insert_into("house")
                .values([("id", 1.into()), ("name", "Ravenclaw".into())])
                .execute(),
        )
        .unwrap();
    }
    let driver = block_on(TursoDriver::open(&path)).unwrap();
    let db = Kiseri::new(SqliteDialect::new(driver));
    let rows = block_on(db.select_from("house").select("name").execute()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<String>("name").unwrap(), "Ravenclaw");
    drop(db);
    let _ = std::fs::remove_dir_all(&directory);
}
