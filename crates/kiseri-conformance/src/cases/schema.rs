//! Schema builders run against the database: tables, constraints, indexes, and DDL in a transaction.

#![allow(missing_docs)]

use kiseri::operation_node::OnModifyForeignAction;
use kiseri::{DatabaseErrorKind, Error};

use super::{assert_refused, table_names};
use crate::Fixture;

fn kind<T: std::fmt::Debug>(result: kiseri::Result<T>) -> DatabaseErrorKind {
    match result {
        Err(Error::Database(error)) => error.kind(),
        other => panic!("expected a database error, got {other:?}"),
    }
}

pub async fn a_text_default_with_a_quote_and_a_backslash_round_trips(f: &Fixture) {
    let incantation = r"Expecto \ 'Patronum'; drop table house --";
    f.db.schema()
        .create_table("spell_note")
        .add_column_with("incantation", f.profile.text_type, |col| col.default_to(incantation))
        .execute()
        .await
        .unwrap();
    let defaults = f.db.insert_into("spell_note").default_values().execute().await;
    if f.profile.default_values {
        defaults.unwrap();
    } else {
        assert!(matches!(defaults, Err(Error::Database(_))), "{defaults:?}");
        f.db.insert_into("spell_note")
            .columns("incantation")
            .expression(kiseri::sql::raw("values (default)"))
            .execute()
            .await
            .unwrap();
    }
    let rows =
        f.db.select_from("spell_note")
            .select("incantation")
            .execute()
            .await
            .unwrap();
    assert_eq!(rows[0].get::<String>("incantation").unwrap(), incantation);
    // The text stayed a value: the seed is intact.
    assert_eq!(f.db.select_from("house").select("id").execute().await.unwrap().len(), 4);
}

pub async fn create_table_runs_with_columns_defaults_and_constraints(f: &Fixture) {
    let db = &f.db;
    let mut relic = db
        .schema()
        .create_table("relic")
        .add_column_with("id", "integer", |col| col.primary_key())
        .add_column_with("name", f.profile.text_type, |col| {
            col.not_null().default_to("Cup 'of' Hufflepuff")
        })
        .add_column_with("owner_id", "integer", |col| {
            match (f.profile.inline_references, f.profile.foreign_key_actions) {
                (true, true) => col.references("wizard.id").on_delete(OnModifyForeignAction::Cascade),
                (true, false) => col.references("wizard.id"),
                (false, _) => col,
            }
        })
        .add_column_with("weight", "integer", |col| col.default_to(2))
        .add_check_constraint("relic_weight_is_positive", kiseri::sql::raw("weight > 0"));
    if f.profile.enforced_keys {
        relic = relic.add_unique_constraint("relic_name_unique", ["name"]);
    } else {
        assert_refused(
            relic
                .clone()
                .add_unique_constraint("relic_name_unique", ["name"])
                .execute()
                .await,
        );
        assert_refused(
            relic
                .clone()
                .add_foreign_key_constraint("relic_owner_id_fk", ["owner_id"], "wizard", ["id"])
                .execute()
                .await,
        );
    }
    if f.profile.enforced_keys && !f.profile.inline_references {
        // The database ignores a column's `references`, so the key is a table constraint.
        relic = relic.add_foreign_key_constraint_with("relic_owner_id_fk", ["owner_id"], "wizard", ["id"], |key| {
            if f.profile.foreign_key_actions {
                key.on_delete(OnModifyForeignAction::Cascade)
            } else {
                key
            }
        });
    }
    relic.execute().await.unwrap();
    assert!(table_names(f).await.contains(&"relic".to_owned()));

    db.insert_into("relic")
        .values([("id", 1.into()), ("owner_id", 1.into())])
        .execute()
        .await
        .unwrap();
    let row = db
        .select_from("relic")
        .select(["name", "weight"])
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<String>("name").unwrap(), "Cup 'of' Hufflepuff");
    assert_eq!(row.get::<i64>("weight").unwrap(), 2);

    async fn insert(f: &Fixture, id: i64, name: &str, weight: i64, owner: i64) -> kiseri::Result<Vec<kiseri::Row>> {
        f.db.insert_into("relic")
            .values([
                ("id", id.into()),
                ("name", name.into()),
                ("weight", weight.into()),
                ("owner_id", owner.into()),
            ])
            .execute()
            .await
    }
    assert_eq!(kind(insert(f, 2, "Sword", -1, 1).await), DatabaseErrorKind::CheckViolation);
    insert(f, 2, "Sword", 1, 1).await.unwrap();
    if !f.profile.enforced_keys {
        // The same key, the same name, and an owner that does not exist.
        insert(f, 2, "Sword", 1, 99).await.unwrap();
        assert_eq!(db.select_from("relic").select("id").execute().await.unwrap().len(), 3);
        return;
    }
    assert_eq!(kind(insert(f, 3, "Sword", 1, 1).await), DatabaseErrorKind::UniqueViolation);
    assert_eq!(
        kind(insert(f, 3, "Locket", 1, 99).await),
        DatabaseErrorKind::ForeignKeyViolation
    );

    if f.profile.foreign_key_actions {
        // The owner's row goes, and `on delete cascade` takes the relics with it.
        db.delete_from("wizard")
            .and_where("id", "=", 1)
            .execute()
            .await
            .unwrap();
        assert!(db.select_from("relic").select("id").execute().await.unwrap().is_empty());
    } else {
        // The key restricts, and the database refuses the actions the compiler refused before it.
        let delete = db.delete_from("wizard").and_where("id", "=", 1).execute().await;
        assert_eq!(kind(delete), DatabaseErrorKind::ForeignKeyViolation);
        assert_eq!(db.select_from("relic").select("id").execute().await.unwrap().len(), 2);
        for action in [
            OnModifyForeignAction::Cascade,
            OnModifyForeignAction::SetNull,
            OnModifyForeignAction::SetDefault,
        ] {
            assert_refused(
                db.schema()
                    .create_table("amulet")
                    .add_column_with("owner_id", "integer", |col| col.references("wizard.id").on_delete(action))
                    .execute()
                    .await,
            );
        }
    }
}

pub async fn create_table_as_and_drop_table_run(f: &Fixture) {
    let db = &f.db;
    let as_select = db
        .schema()
        .create_table("slytherin")
        .as_(
            db.select_from("wizard")
                .select(["first_name", "house_id"])
                .and_where("house_id", "=", 2),
        )
        .execute()
        .await;
    if !f.profile.create_table_as {
        // SQL Server writes `select .. into` instead; the server rejects `create table .. as`.
        assert!(matches!(as_select, Err(Error::Database(_))), "{as_select:?}");
        db.schema()
            .create_table("slytherin")
            .add_column("first_name", f.profile.text_type)
            .execute()
            .await
            .unwrap();
        db.schema().drop_table("slytherin").if_exists().execute().await.unwrap();
        db.schema().drop_table("slytherin").if_exists().execute().await.unwrap();
        assert!(db.schema().drop_table("slytherin").execute().await.is_err());
        assert!(!table_names(f).await.contains(&"slytherin".to_owned()));
        return;
    }
    as_select.unwrap();
    let rows = db
        .select_from("slytherin")
        .select("first_name")
        .execute()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<String>("first_name").unwrap(), "Draco");
    assert!(table_names(f).await.contains(&"slytherin".to_owned()));

    db.schema().drop_table("slytherin").if_exists().execute().await.unwrap();
    db.schema().drop_table("slytherin").if_exists().execute().await.unwrap();
    assert!(db.schema().drop_table("slytherin").execute().await.is_err());
    assert!(!table_names(f).await.contains(&"slytherin".to_owned()));
}

pub async fn alter_table_runs_the_forms_every_driver_supports(f: &Fixture) {
    let db = &f.db;
    db.schema()
        .create_table("patronus")
        .add_column("form", f.profile.text_type)
        .add_column("wand", f.profile.text_type)
        .execute()
        .await
        .unwrap();
    db.schema()
        .alter_table("patronus")
        .add_column_with("note", f.profile.text_type, |col| col.default_to("none"))
        .execute()
        .await
        .unwrap();
    let (renamed, table) = if f.profile.alter_table_renames {
        db.schema()
            .alter_table("patronus")
            .rename_column("form", "shape")
            .execute()
            .await
            .unwrap();
        ("shape", "charm")
    } else {
        // SQL Server renames through `sp_rename`; the server rejects `rename`.
        let column = db
            .schema()
            .alter_table("patronus")
            .rename_column("form", "shape")
            .execute()
            .await;
        assert!(matches!(column, Err(Error::Database(_))), "{column:?}");
        ("form", "patronus")
    };
    db.schema()
        .alter_table("patronus")
        .drop_column("wand")
        .execute()
        .await
        .unwrap();
    if f.profile.alter_table_renames {
        db.schema()
            .alter_table("patronus")
            .rename_to("charm")
            .execute()
            .await
            .unwrap();
    } else {
        let to = db.schema().alter_table("patronus").rename_to("charm").execute().await;
        assert!(matches!(to, Err(Error::Database(_))), "{to:?}");
    }

    db.insert_into(table)
        .values([(renamed, "Stag".into())])
        .execute()
        .await
        .unwrap();
    let row = db
        .select_from(table)
        .select(["note", renamed])
        .execute_take_first_or_throw()
        .await
        .unwrap();
    assert_eq!(row.get::<String>("note").unwrap(), "none");
    assert_eq!(row.get::<String>(renamed).unwrap(), "Stag");
    let names = table_names(f).await;
    if f.profile.alter_table_renames {
        assert!(names.contains(&"charm".to_owned()) && !names.contains(&"patronus".to_owned()));
    } else {
        assert!(names.contains(&"patronus".to_owned()) && !names.contains(&"charm".to_owned()));
    }
}

pub async fn indexes_run_and_enforce_uniqueness(f: &Fixture) {
    let db = &f.db;
    db.schema()
        .create_table("student")
        .add_column("first_name", f.profile.text_type)
        .add_column("last_name", f.profile.text_type)
        .add_column("year", "integer")
        .execute()
        .await
        .unwrap();
    if !f.profile.create_index {
        let plain = || {
            db.schema()
                .create_index("student_name_index")
                .on("student")
                .column("last_name")
        };
        assert_refused(plain().unique().execute().await);
        let created = plain().execute().await;
        assert!(matches!(created, Err(Error::Database(_))), "{created:?}");
        return;
    }
    let index = || {
        db.schema()
            .create_index("student_name_index")
            .unique()
            .on("student")
            .columns(["first_name", "last_name desc"])
    };
    if !f.profile.index_if_exists {
        assert_refused(index().if_not_exists().execute().await);
    }
    if !f.profile.partial_indexes {
        assert_refused(index().and_where("year", ">", 0).execute().await);
    }
    let mut named = index();
    if f.profile.index_if_exists {
        named = named.if_not_exists();
    }
    if f.profile.partial_indexes {
        named = named.and_where("year", ">", 0);
    }
    named.execute().await.unwrap();
    let lower_index = || {
        db.schema()
            .create_index("student_lower_name_index")
            .on("student")
            .column_expr(kiseri::sql::raw("(lower(last_name))"))
    };
    if f.profile.functional_indexes {
        lower_index().execute().await.unwrap();
    } else {
        assert!(
            matches!(lower_index().execute().await, Err(Error::Database(_))),
            "the server rejects an index on an expression"
        );
    }

    async fn enroll(f: &Fixture) -> kiseri::Result<Vec<kiseri::Row>> {
        f.db.insert_into("student")
            .values([
                ("first_name", "Harry".into()),
                ("last_name", "Potter".into()),
                ("year", 5.into()),
            ])
            .execute()
            .await
    }
    enroll(f).await.unwrap();
    assert_eq!(kind(enroll(f).await), DatabaseErrorKind::UniqueViolation);

    let drop = |name: &str| {
        let drop = db.schema().drop_index(name);
        if f.profile.drop_index_on_table {
            drop.on("student")
        } else {
            drop
        }
    };
    drop("student_name_index").execute().await.unwrap();
    enroll(f).await.unwrap();
    // Dropping without `if exists` finds the second index, so it was created. A database with no
    // functional index has no second index, and `if exists` is tried on the first, already dropped.
    let last = if f.profile.functional_indexes {
        drop("student_lower_name_index").execute().await.unwrap();
        "student_lower_name_index"
    } else {
        "student_name_index"
    };
    if f.profile.drop_index_if_exists {
        drop(last).if_exists().execute().await.unwrap();
    } else {
        assert_refused(drop(last).if_exists().execute().await);
    }
}

pub async fn ddl_runs_inside_a_transaction_and_rolls_back_with_it(f: &Fixture) {
    if super::refuses_transactions(f).await {
        return;
    }
    f.db.transaction()
        .execute(async |trx| {
            trx.schema()
                .create_table("scroll")
                .add_column("title", "text")
                .execute()
                .await
        })
        .await
        .unwrap();
    assert!(table_names(f).await.contains(&"scroll".to_owned()));

    let outcome =
        f.db.transaction()
            .execute(async |trx| {
                trx.schema()
                    .create_table("broom")
                    .add_column("id", "integer")
                    .execute()
                    .await?;
                Err::<(), _>(Error::NoResult)
            })
            .await;
    assert!(outcome.is_err());
    // Without transactional DDL the `create table` committed as it ran.
    assert_eq!(table_names(f).await.contains(&"broom".to_owned()), !f.profile.transactional_ddl);
}
