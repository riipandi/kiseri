//! Running queries on the DuckDB driver: reads and writes, row counts, streaming in chunks, and
//! DuckDB's own error text. In-memory databases unless a file is the point.

#![cfg(feature = "driver")]

mod common;

use std::pin::pin;

use futures_core::Stream;
use kiseri::driver::Driver;
use kiseri::{DatabaseErrorKind as Kind, sql};

use common::{block_on, run, seeded};

#[test]
fn a_select_reads_rows_and_a_count_column_stays_a_result_set() {
    let (_driver, db) = seeded();

    let rows = block_on(
        db.select_from("wizard")
            .select(["first_name", "year"])
            .and_where("house_id", "=", 1)
            .order_by("id")
            .execute(),
    )
    .unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].get::<String>("first_name").unwrap(), "Harry");
    assert_eq!(rows[0].get::<i64>("year").unwrap(), 5);
    assert_eq!(rows[2].get::<Option<i64>>("year").unwrap(), None);

    // A select keeps its rows even when its one column is called `Count`.
    let row = block_on(
        db.select_from("wizard")
            .select_expr(|eb| [eb.fn_().count_all().as_("Count")])
            .execute_take_first_or_throw(),
    )
    .unwrap();
    assert_eq!(row.get::<i64>("Count").unwrap(), 6);
}

#[test]
fn writes_report_the_rows_they_changed_and_no_insert_id() {
    let (_driver, db) = seeded();

    let inserted = block_on(
        db.insert_into("spell")
            .values([
                ("id", 4.into()),
                ("name", "Lumos".into()),
                ("incantation", "Lumos".into()),
            ])
            .execute_result(),
    )
    .unwrap();
    assert_eq!(inserted.num_inserted_or_updated_rows, Some(1));
    assert_eq!(inserted.insert_id, None);

    let updated = block_on(
        db.update_table("wizard")
            .set("year", 6)
            .and_where("house_id", "=", 1)
            .execute_result(),
    )
    .unwrap();
    assert_eq!(updated.num_updated_rows, 3);

    let deleted = block_on(db.delete_from("spell").and_where("id", ">", 1).execute_result()).unwrap();
    assert_eq!(deleted.num_deleted_rows, 3);

    // Nothing matched: the count is still reported, as zero.
    let none = block_on(db.delete_from("spell").and_where("id", ">", 100).execute_result()).unwrap();
    assert_eq!(none.num_deleted_rows, 0);
}

#[test]
fn returning_gives_the_written_rows() {
    let (_driver, db) = seeded();
    let row = block_on(
        db.insert_into("spell")
            .values([("id", 9.into()), ("name", "Alohomora".into())])
            .returning(["id", "name"])
            .execute_take_first_or_throw(),
    )
    .unwrap();
    assert_eq!(row.get::<i64>("id").unwrap(), 9);
    assert_eq!(row.get::<String>("name").unwrap(), "Alohomora");
}

#[test]
fn a_raw_statement_runs_ddl_and_returns_rows() {
    let (_driver, db) = seeded();
    block_on(sql::raw("create sequence owl_id").execute(&db)).unwrap();
    let rows = block_on(sql::raw("select nextval('owl_id') as id").execute(&db)).unwrap();
    assert_eq!(rows[0].get::<i64>("id").unwrap(), 1);
    let rows = block_on(sql::raw("select 1 as a, 'Hedwig' as b").execute(&db)).unwrap();
    assert_eq!(rows[0].get::<String>("b").unwrap(), "Hedwig");
}

#[test]
fn a_value_binds_as_a_parameter() {
    let (_driver, db) = seeded();
    let rows = block_on(
        db.select_from("wizard")
            .select("first_name")
            .and_where("last_name", "=", "Granger'); drop table wizard; --")
            .execute(),
    )
    .unwrap();
    assert!(rows.is_empty());
    assert_eq!(block_on(db.select_from("wizard").select_all().execute()).unwrap().len(), 6);
}

#[test]
fn errors_carry_duckdbs_text_and_a_kind() {
    let (_driver, db) = seeded();

    let error = block_on(db.select_from("owl").select_all().execute()).unwrap_err();
    assert!(error.to_string().contains("Table with name owl does not exist"), "{error}");

    let violation = |result: kiseri::Result<_>| match result.unwrap_err() {
        kiseri::Error::Database(database) => database,
        other => panic!("{other:?}"),
    };

    let primary = violation(block_on(
        db.insert_into("spell")
            .values([("id", 1.into()), ("name", "Duplicate".into())])
            .execute_result(),
    ));
    assert_eq!(primary.kind(), Kind::UniqueViolation);
    assert_eq!(primary.code(), None);

    let unique = violation(block_on(
        db.insert_into("spell")
            .values([("id", 10.into()), ("name", "Patronus Charm".into())])
            .execute_result(),
    ));
    assert_eq!(unique.kind(), Kind::UniqueViolation);

    let not_null = violation(block_on(db.insert_into("spell").values([("id", 11.into())]).execute_result()));
    assert_eq!(not_null.kind(), Kind::NotNullViolation);
    assert_eq!(not_null.table(), Some("spell"));

    let check = violation(block_on(
        db.insert_into("wizard")
            .values([
                ("id", 20.into()),
                ("first_name", "Neville".into()),
                ("last_name", "Longbottom".into()),
                ("year", 0.into()),
            ])
            .execute_result(),
    ));
    assert_eq!(check.kind(), Kind::CheckViolation);

    let foreign = violation(block_on(
        db.insert_into("wizard")
            .values([
                ("id", 21.into()),
                ("first_name", "Neville".into()),
                ("last_name", "Longbottom".into()),
                ("house_id", 99.into()),
            ])
            .execute_result(),
    ));
    assert_eq!(foreign.kind(), Kind::ForeignKeyViolation);
}

#[test]
fn a_second_statement_is_refused_before_duckdb_runs_any() {
    let (_driver, db) = seeded();
    let error =
        block_on(sql::raw("insert into spell (id, name) values (50, 'Lumos'); select 1").execute(&db)).unwrap_err();
    assert!(error.to_string().contains("Multiple statements"), "{error}");
    let rows = block_on(db.select_from("spell").select("id").and_where("id", "=", 50).execute()).unwrap();
    assert!(rows.is_empty(), "the first statement did not run");

    // A trailing semicolon, a quoted semicolon, and a comment are one statement.
    block_on(sql::raw("select 1;").execute(&db)).unwrap();
    block_on(sql::raw("select ';' as a -- ; select 2").execute(&db)).unwrap();
    block_on(sql::raw("select 'a''b;c' as a /* ; */").execute(&db)).unwrap();
}

#[test]
fn a_stream_reads_in_bounded_chunks() {
    let (driver, db) = seeded();
    block_on(run(
        &driver,
        &["create table charm as select range as id, 'Charm ' || range as name from range(10000)"],
    ))
    .unwrap();
    let query = db
        .select_from("charm")
        .select(["id", "name"])
        .order_by("id")
        .compile()
        .unwrap();

    let mut connection = block_on(driver.acquire_connection()).unwrap();
    let (mut rows, mut chunks, mut last) = (0, 0, -1);
    block_on(async {
        use std::future::poll_fn;
        let mut stream = pin!(connection.stream_query(&query, 100));
        while let Some(chunk) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
            let chunk = chunk.unwrap();
            assert!(!chunk.rows.is_empty() && chunk.rows.len() <= 100);
            for row in &chunk.rows {
                let id = row.get::<i64>("id").unwrap();
                assert!(id > last);
                last = id;
            }
            rows += chunk.rows.len();
            chunks += 1;
        }
    });
    assert_eq!((rows, chunks), (10_000, 100));
}
