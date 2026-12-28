//! What the dialect and the driver do against a real MariaDB (`MARIADB_URL`, see `.env.example`):
//! the flavor read at connect, `returning`, a failed check, the catalog, and an index that exists.
//! Each test makes its own tables, named for the test, and drops them.
//!
//! Ignored by default; `just test-mariadb` runs them with `--include-ignored`.

#![cfg(feature = "driver")]

mod against_mariadb {
    use std::time::Duration;

    use kiseri::sql;
    use kiseri::{DatabaseErrorKind, Error, Kiseri, Value};
    use kiseri_mysql::{AnyMysqlDialect, MariadbDialect, MysqlDialect, MysqlDriver};
    use mysql_async::prelude::Queryable;

    fn url() -> String {
        std::env::var("MARIADB_URL").expect("MARIADB_URL must point at the test database (see .env.example)")
    }

    fn driver() -> MysqlDriver {
        MysqlDriver::builder(&url())
            .max_size(2)
            .wait_timeout(Duration::from_secs(5))
            .build()
            .unwrap()
    }

    async fn run(db: &Kiseri, statement: &'static str) {
        sql::raw(statement).execute(db).await.unwrap();
    }

    /// Makes `table` fresh: dropped, then created by `ddl`, and dropped again when the test ends.
    struct Table(&'static str);

    impl Table {
        async fn new(db: &Kiseri, name: &'static str, ddl: &'static str) -> Self {
            run(db, Box::leak(format!("drop table if exists {name}").into_boxed_str())).await;
            run(db, ddl).await;
            Self(name)
        }
    }

    impl Drop for Table {
        fn drop(&mut self) {
            let name = self.0;
            // From a thread of its own: the test's runtime may be shutting down.
            std::thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap()
                    .block_on(async {
                        let opts = mysql_async::Opts::from_url(&url().replacen("mariadb://", "mysql://", 1)).unwrap();
                        let mut conn = mysql_async::Conn::new(opts).await.unwrap();
                        let _ = conn.query_drop(format!("drop table if exists {name}")).await;
                    });
            })
            .join()
            .unwrap();
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs MARIADB_URL"]
    async fn connect_reads_a_mariadb_server_as_the_mariadb_dialect() {
        let dialect = kiseri_mysql::connect(&url()).await.unwrap();
        assert!(matches!(dialect, AnyMysqlDialect::Mariadb(_)), "{dialect:?}");
        let db = Kiseri::new(dialect);
        let rows = sql::raw("select 1 as one").execute(&db).await.unwrap();
        assert_eq!(rows[0].get::<i64>("one").unwrap(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs MARIADB_URL"]
    async fn a_dialect_that_does_not_match_the_server_still_runs() {
        // The pick wins: the MySQL dialect on a MariaDB server logs a warning and works.
        let db = Kiseri::new(MysqlDialect::new(driver()));
        let rows = sql::raw("select 1 as one").execute(&db).await.unwrap();
        assert_eq!(rows[0].get::<i64>("one").unwrap(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs MARIADB_URL"]
    async fn returning_runs_on_an_insert_and_a_delete_and_is_refused_on_an_update() {
        let db = Kiseri::new(MariadbDialect::new(driver()));
        let _table = Table::new(
            &db,
            "mdb_wand",
            "create table mdb_wand (id int auto_increment primary key, wood varchar(40) not null)",
        )
        .await;

        let inserted = db
            .insert_into("mdb_wand")
            .values(vec![
                vec![("wood", Value::from("Holly"))],
                vec![("wood", Value::from("Vine"))],
            ])
            .returning(["id", "wood"])
            .execute()
            .await
            .unwrap();
        assert_eq!(inserted.len(), 2);
        assert_eq!(inserted[0].get::<String>("wood").unwrap(), "Holly");
        let first = inserted[0].get::<i64>("id").unwrap();

        let error = db
            .update_table("mdb_wand")
            .set("wood", "Elder")
            .returning_all()
            .compile()
            .unwrap_err();
        assert!(
            matches!(error, Error::UnsupportedClause { dialect: "MariaDB", .. }),
            "{error:?}"
        );

        let deleted = db
            .delete_from("mdb_wand")
            .and_where("id", "=", first)
            .returning(["wood"])
            .execute()
            .await
            .unwrap();
        assert_eq!(deleted.len(), 1);
        assert_eq!(deleted[0].get::<String>("wood").unwrap(), "Holly");
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs MARIADB_URL"]
    async fn a_failed_check_is_error_4025_and_a_check_violation() {
        let db = Kiseri::new(MariadbDialect::new(driver()));
        let _table = Table::new(
            &db,
            "mdb_owl",
            "create table mdb_owl (id int primary key, age int, constraint mdb_owl_age check (age > 0))",
        )
        .await;
        let error = db
            .insert_into("mdb_owl")
            .values([("id", Value::from(1)), ("age", Value::from(-1))])
            .execute()
            .await
            .unwrap_err();
        let Error::Database(error) = error else {
            panic!("expected a database error, got {error:?}")
        };
        assert_eq!(error.code(), Some("4025"));
        assert_eq!(error.kind(), DatabaseErrorKind::CheckViolation);
        assert_eq!(error.constraint(), Some("mdb_owl_age"));
        assert_eq!(error.table(), Some("mdb_owl"));
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs MARIADB_URL"]
    async fn the_introspector_reads_the_text_null_default_as_no_default() {
        let db = Kiseri::new(MariadbDialect::new(driver()));
        let _table = Table::new(
            &db,
            "mdb_broom",
            "create table mdb_broom (id int primary key, brand varchar(40), speed int default 70, \
             model varchar(40) default 'Nimbus')",
        )
        .await;
        let tables = db.introspection().get_tables().await.unwrap();
        let broom = tables.iter().find(|table| table.name == "mdb_broom").unwrap();
        let has_default = |name: &str| {
            broom
                .columns
                .iter()
                .find(|col| col.name == name)
                .unwrap_or_else(|| panic!("no column {name}"))
                .has_default_value
        };
        assert!(!has_default("id"));
        assert!(!has_default("brand"), "a nullable column with no default reports the text NULL");
        assert!(has_default("speed"));
        assert!(has_default("model"));
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs MARIADB_URL"]
    async fn create_index_if_not_exists_and_drop_index_if_exists_run() {
        let db = Kiseri::new(MariadbDialect::new(driver()));
        let _table = Table::new(
            &db,
            "mdb_potion",
            "create table mdb_potion (id int primary key, name varchar(40))",
        )
        .await;
        for _ in 0..2 {
            db.schema()
                .create_index("mdb_potion_name")
                .if_not_exists()
                .on("mdb_potion")
                .column("name")
                .execute()
                .await
                .unwrap();
        }
        for _ in 0..2 {
            db.schema()
                .drop_index("mdb_potion_name")
                .if_exists()
                .on("mdb_potion")
                .execute()
                .await
                .unwrap();
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs MARIADB_URL"]
    async fn a_second_statement_on_the_text_protocol_is_refused_and_the_table_remains() {
        let db = Kiseri::new(MariadbDialect::new(driver()));
        let _table = Table::new(
            &db,
            "mdb_text_spell",
            "create table mdb_text_spell (id int primary key, name varchar(40) not null)",
        )
        .await;
        db.insert_into("mdb_text_spell")
            .values([("id", Value::from(1)), ("name", Value::from("Lumos"))])
            .execute()
            .await
            .unwrap();

        let error = sql::raw("rollback; drop table mdb_text_spell")
            .execute(&db)
            .await
            .unwrap_err();
        assert!(
            matches!(&error, Error::Driver(inner) if inner.to_string().contains("Multiple statements provided")),
            "{error}"
        );
        let rows = db.select_from("mdb_text_spell").select("id").execute().await.unwrap();
        assert_eq!(rows.len(), 1, "the table remains");
    }
}
