//! The introspector reads tables, views, and columns of the case's own database.

#![allow(missing_docs)]

use kiseri::Error;
use kiseri::introspection::{DatabaseMetadataOptions, TableMetadata};

use super::{table_names, tables_of};
use crate::Fixture;

/// A column as `(name, is_nullable, is_auto_incrementing, has_default_value)`.
fn shape(table: &TableMetadata) -> Vec<(&str, bool, bool, bool)> {
    table
        .columns
        .iter()
        .map(|c| (c.name.as_str(), c.is_nullable, c.is_auto_incrementing, c.has_default_value))
        .collect()
}

pub async fn introspection_lists_tables_views_and_columns(f: &Fixture) {
    f.db.schema()
        .create_table("broom")
        .add_column_with("name", "text", |col| col.not_null().default_to("Nimbus 2000"))
        .add_column("price", "integer")
        .execute()
        .await
        .unwrap();
    f.run(&["create view broom_names as select name from broom"])
        .await
        .unwrap();

    let tables = tables_of(f, DatabaseMetadataOptions::default()).await;
    let mut names: Vec<_> = tables.iter().map(|table| table.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["artifact", "broom", "broom_names", "house", "spell", "wizard"]);
    let by_name = |name: &str| tables.iter().find(|table| table.name == name).unwrap();
    assert!(
        tables
            .iter()
            .all(|table| table.is_view == (table.name == "broom_names"))
    );
    assert!(tables.iter().all(|table| !table.is_foreign && table.schema == f.schema));

    assert_eq!(
        shape(by_name("broom")),
        [("name", false, false, true), ("price", true, false, false)]
    );
    assert_eq!(shape(by_name("broom_names")), [("name", true, false, false)]);
    assert_eq!(
        shape(by_name("house"))[1..],
        [("name", false, false, false), ("founder", true, false, false)]
    );
    // A key column that the database fills in is auto-incrementing and has no default expression;
    // whether it reads as nullable differs between databases, so it is left out.
    let wizard = shape(by_name("wizard"));
    assert_eq!((wizard[0].0, wizard[0].2, wizard[0].3), ("id", true, false));
    assert_eq!(
        wizard[1..],
        [
            ("first_name", false, false, false),
            ("last_name", false, false, false),
            ("house_id", true, false, false),
            ("year", true, false, false),
        ]
    );
}

pub async fn the_migration_table_is_left_out_unless_asked(f: &Fixture) {
    f.db.schema()
        .create_table("kiseri_migration")
        .add_column_with("name", "text", |col| col.primary_key())
        .execute()
        .await
        .unwrap();
    let has_migration = |tables: &[TableMetadata]| tables.iter().any(|table| table.name == "kiseri_migration");
    assert!(!has_migration(&tables_of(f, DatabaseMetadataOptions::default()).await));
    assert!(has_migration(
        &tables_of(
            f,
            DatabaseMetadataOptions {
                with_internal_tables: true
            }
        )
        .await
    ));
}

pub async fn introspection_reads_through_a_transaction_and_sees_its_ddl(f: &Fixture) {
    let seen =
        f.db.transaction(async |trx| {
            trx.schema()
                .create_table("scroll")
                .add_column("title", "text")
                .execute()
                .await?;
            let tables = trx.introspection().get_tables().await?;
            Ok::<_, Error>(tables.iter().any(|table| table.name == "scroll"))
        })
        .await
        .unwrap();
    assert!(seen);
    assert!(table_names(f).await.contains(&"scroll".to_owned()));
}
