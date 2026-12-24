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
        .add_column_with("name", f.profile.text_type, |col| col.not_null().default_to("Nimbus 2000"))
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
        [
            ("name", false, false, true),
            ("price", f.profile.nullable_by_default, false, false)
        ]
    );
    // A view reads as nullable with no default, except where the database keeps the table's shape
    // or, as SQL Server does, the nullability alone.
    let view = if f.profile.view_columns_keep_shape {
        [("name", false, false, true)]
    } else {
        [("name", !f.profile.view_columns_keep_nullability, false, false)]
    };
    assert_eq!(shape(by_name("broom_names")), view);
    assert_eq!(
        shape(by_name("house"))[1..],
        [("name", false, false, false), ("founder", true, false, false)]
    );
    // A key column that the database fills in is auto-incrementing and has no default expression,
    // except where a default expression is what fills it;
    // whether it reads as nullable differs between databases, so it is left out.
    let wizard = shape(by_name("wizard"));
    let auto = f.profile.auto_increment;
    assert_eq!((wizard[0].0, wizard[0].2, wizard[0].3), ("id", auto, !auto));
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
        .add_column_with("name", f.profile.text_type, |col| col.primary_key())
        .execute()
        .await
        .unwrap();
    let has_migration = |tables: &[TableMetadata]| tables.iter().any(|table| table.name == "kiseri_migration");
    assert!(!has_migration(&tables_of(f, DatabaseMetadataOptions::default()).await));
    assert!(has_migration(
        &tables_of(
            f,
            DatabaseMetadataOptions {
                with_internal_tables: true,
                ..Default::default()
            }
        )
        .await
    ));
}

pub async fn a_renamed_migration_table_is_left_out_instead(f: &Fixture) {
    for name in ["kiseri_migration", "schema_history"] {
        f.db.schema()
            .create_table(name)
            .add_column_with("name", f.profile.text_type, |col| col.primary_key())
            .execute()
            .await
            .unwrap();
    }
    let listed = async |options: DatabaseMetadataOptions| -> (bool, bool) {
        let tables = tables_of(f, options).await;
        let has = |name: &str| tables.iter().any(|table| table.name == name);
        (has("kiseri_migration"), has("schema_history"))
    };
    let renamed = |name: &str, with_internal_tables: bool| DatabaseMetadataOptions {
        with_internal_tables,
        migration_table: Some(name.to_owned()),
    };

    assert_eq!(listed(renamed("schema_history", false)).await, (true, false));
    assert_eq!(listed(renamed("schema_history", true)).await, (true, true));
    // The qualified form names this case's schema (`main` on SQLite), where the table lives.
    let home = f.schema.as_deref().unwrap_or("main");
    assert_eq!(listed(renamed(&format!("{home}.schema_history"), false)).await, (true, false));
    // Another schema holds no such table here, so nothing is left out.
    assert_eq!(listed(renamed("elsewhere.schema_history", false)).await, (true, true));

    let error =
        f.db.introspection()
            .get_tables_with(renamed("a.b.c", false))
            .await
            .unwrap_err();
    assert!(matches!(error, Error::InvalidReference { .. }), "{error:?}");
}

pub async fn introspection_reads_through_a_transaction_and_sees_its_ddl(f: &Fixture) {
    if super::refuses_transactions(f).await {
        return;
    }
    let seen =
        f.db.transaction()
            .execute(async |trx| {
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
