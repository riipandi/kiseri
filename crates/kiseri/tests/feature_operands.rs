//! The `json`, `uuid`, and `jiff` types as operands of `and_where`, `having`, `set`, and `val`,
//! bound as parameters without a `Value::from` wrapper. Run with `--all-features`.

#![cfg(any(feature = "json", feature = "uuid", feature = "jiff"))]

#[macro_use]
mod common;

use common::{expected, test_sql};

#[cfg(feature = "uuid")]
#[test]
fn a_uuid_binds_in_where_and_set() {
    let owl = uuid::Uuid::parse_str("6f1b9c3e-2a4d-4c8e-9b1a-5d7e8f0a1b2c").unwrap();
    test_sql(
        |db| db.select_from("owl").select_all().and_where("id", "=", owl).compile(),
        expected(r#"select * from "owl" where "id" = $1"#, params![owl]),
        expected(r#"select * from "owl" where "id" = ?"#, params![owl]),
    );
    test_sql(
        |db| {
            db.update_table("owl")
                .set("id", owl)
                .and_where("name", "=", "Hedwig")
                .compile()
        },
        expected(r#"update "owl" set "id" = $1 where "name" = $2"#, params![owl, "Hedwig"]),
        expected(r#"update "owl" set "id" = ? where "name" = ?"#, params![owl, "Hedwig"]),
    );
    test_sql(
        |db| {
            db.select_from("owl")
                .select_all()
                .and_where("id", "in", [owl])
                .compile()
        },
        expected(r#"select * from "owl" where "id" in ($1)"#, params![owl]),
        expected(r#"select * from "owl" where "id" in (?)"#, params![owl]),
    );
}

#[cfg(feature = "json")]
#[test]
fn a_json_value_binds_in_where_and_set() {
    let letter = serde_json::json!({"to": "Harry Potter", "from": "Hogwarts"});
    test_sql(
        |db| {
            db.select_from("owl")
                .select_all()
                .and_where("letter", "=", letter.clone())
                .compile()
        },
        expected(r#"select * from "owl" where "letter" = $1"#, params![letter.clone()]),
        expected(r#"select * from "owl" where "letter" = ?"#, params![letter.clone()]),
    );
    test_sql(
        |db| db.update_table("owl").set("letter", letter.clone()).compile(),
        expected(r#"update "owl" set "letter" = $1"#, params![letter.clone()]),
        expected(r#"update "owl" set "letter" = ?"#, params![letter.clone()]),
    );
    // `null` is a JSON document, not an SQL `null`.
    test_sql(
        |db| {
            db.select_from("owl")
                .select_all()
                .and_where("letter", "=", serde_json::Value::Null)
                .compile()
        },
        expected(r#"select * from "owl" where "letter" = $1"#, params![serde_json::Value::Null]),
        expected(r#"select * from "owl" where "letter" = ?"#, params![serde_json::Value::Null]),
    );
}

#[cfg(feature = "jiff")]
#[test]
fn jiff_types_bind_in_where_set_and_having() {
    use jiff::civil::{date, datetime, time};

    let day = date(1991, 7, 31);
    let hour = time(7, 30, 5, 0);
    let stamp = datetime(1991, 7, 31, 7, 30, 5, 0);
    let instant: jiff::Timestamp = "1991-07-31T07:30:05Z".parse().unwrap();

    test_sql(
        |db| {
            db.select_from("letter")
                .select_all()
                .and_where("written_on", ">=", day)
                .and_where("opened_at", "<", hour)
                .and_where("sent_at", "=", stamp)
                .and_where("delivered_at", "<=", instant)
                .compile()
        },
        expected(
            r#"select * from "letter" where "written_on" >= $1 and "opened_at" < $2 and "sent_at" = $3 and "delivered_at" <= $4"#,
            params![day, hour, stamp, instant],
        ),
        expected(
            r#"select * from "letter" where "written_on" >= ? and "opened_at" < ? and "sent_at" = ? and "delivered_at" <= ?"#,
            params![day, hour, stamp, instant],
        ),
    );
    test_sql(
        |db| {
            db.update_table("letter")
                .set("written_on", day)
                .set("delivered_at", instant)
                .compile()
        },
        expected(
            r#"update "letter" set "written_on" = $1, "delivered_at" = $2"#,
            params![day, instant],
        ),
        expected(
            r#"update "letter" set "written_on" = ?, "delivered_at" = ?"#,
            params![day, instant],
        ),
    );
    test_sql(
        |db| {
            db.select_from("letter")
                .select_all()
                .group_by("owl")
                .having("written_on", ">", day)
                .compile()
        },
        expected(
            r#"select * from "letter" group by "owl" having "written_on" > $1"#,
            params![day],
        ),
        expected(r#"select * from "letter" group by "owl" having "written_on" > ?"#, params![day]),
    );
}
