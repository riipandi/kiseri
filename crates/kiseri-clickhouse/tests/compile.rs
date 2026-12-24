//! The SQL `ClickhouseDialect` compiles: the text and the parameters of each builder form
//! ClickHouse runs, and the clauses it refuses.

use kiseri::operation_node::OnModifyForeignAction;
use kiseri::query_compiler::Clause;
use kiseri::{CompiledQuery, Error, ExplainFormat, JsonOp, Kiseri, Result, Value, sql};
use kiseri_clickhouse::ClickhouseDialect;

fn db() -> Kiseri {
    Kiseri::new(ClickhouseDialect::compile_only())
}

#[track_caller]
fn check(query: Result<CompiledQuery>, sql: &str, parameters: impl Into<Vec<Value>>) {
    let query = query.unwrap();
    assert_eq!(query.sql, sql);
    assert_eq!(query.parameters, parameters.into());
}

#[track_caller]
fn refused(query: Result<CompiledQuery>, clause: Clause) {
    match query {
        Ok(query) => panic!("compiled {:?}, expected a refusal of {}", query.sql, clause.name()),
        Err(Error::UnsupportedClause { clause: name, dialect }) => {
            assert_eq!(name, clause.name());
            assert_eq!(dialect, "ClickHouse");
        }
        Err(other) => panic!("unexpected error {other:?}"),
    }
}

// values and names

#[test]
fn a_placeholder_names_the_type_of_its_value() {
    check(
        db().insert_into("wizard")
            .values([
                ("id", Value::from(1)),
                ("name", "Hermione".into()),
                ("height", 1.65.into()),
                ("alive", true.into()),
                ("house", Value::Null),
                ("wand", vec![0x5c_u8, 0x27].into()),
            ])
            .compile(),
        r#"insert into "wizard" ("id", "name", "height", "alive", "house", "wand") values ({p1:Int64}, {p2:String}, {p3:Float64}, {p4:Bool}, {p5:Nullable(String)}, {p6:String})"#,
        [
            1.into(),
            "Hermione".into(),
            1.65.into(),
            true.into(),
            Value::Null,
            vec![0x5c_u8, 0x27].into(),
        ],
    );
}

#[cfg(feature = "jiff")]
#[test]
fn a_date_and_a_time_name_the_type_that_keeps_their_fraction() {
    let date = jiff::civil::date(1998, 5, 2);
    let time = jiff::civil::time(23, 59, 58, 0);
    let sent = date.to_datetime(time);
    let instant: jiff::Timestamp = "1998-05-02T23:59:58.123456Z".parse().unwrap();
    check(
        db().insert_into("owl_post")
            .values([
                ("day", Value::Date(date)),
                ("hour", Value::Time(time)),
                ("sent_at", Value::DateTime(sent)),
                ("read_at", Value::Timestamp(instant)),
            ])
            .compile(),
        r#"insert into "owl_post" ("day", "hour", "sent_at", "read_at") values ({p1:Date32}, {p2:String}, {p3:DateTime64(6, 'UTC')}, {p4:DateTime64(6, 'UTC')})"#,
        [
            Value::Date(date),
            Value::Time(time),
            Value::DateTime(sent),
            Value::Timestamp(instant),
        ],
    );
}

#[cfg(all(feature = "json", feature = "uuid"))]
#[test]
fn json_and_uuid_values_are_strings() {
    let profile = serde_json::json!({"patronus": "stag"});
    let id = uuid::Uuid::from_u128(7);
    check(
        db().insert_into("owl_post")
            .values([("id", Value::Uuid(id)), ("profile", Value::Json(profile.clone()))])
            .compile(),
        r#"insert into "owl_post" ("id", "profile") values ({p1:String}, {p2:String})"#,
        [Value::Uuid(id), Value::Json(profile)],
    );
}

#[test]
fn the_text_of_a_value_never_reaches_the_sql() {
    check(
        db().select_from("wizard")
            .select("id")
            .and_where("name", "=", r"} or 1 = 1 -- \' {p1:Int64}")
            .limit(2)
            .offset(1)
            .compile(),
        r#"select "id" from "wizard" where "name" = {p1:String} limit {p2:Int64} offset {p3:Int64}"#,
        [r"} or 1 = 1 -- \' {p1:Int64}".into(), 2.into(), 1.into()],
    );
}

#[test]
fn an_identifier_escapes_the_quote_and_the_backslash() {
    check(
        db().select_from("wizard")
            .select_expr(|eb| {
                [
                    eb.val(1).as_(r#"a"b"#),
                    eb.val(2).as_(r"c\"),
                    eb.val(3).as_(r#"d\" as "e"#),
                ]
            })
            .compile(),
        r#"select {p1:Int64} as "a""b", {p2:Int64} as "c\\", {p3:Int64} as "d\\"" as ""e" from "wizard""#,
        [1.into(), 2.into(), 3.into()],
    );
}

#[test]
fn a_text_default_escapes_the_quote_and_the_backslash() {
    check(
        db().schema()
            .create_table("incantation")
            .add_column_with("a", "text", |col| col.default_to("it's"))
            .add_column_with("b", "text", |col| col.default_to(r"\"))
            .add_column_with("c", "text", |col| col.default_to(r"\'; drop table wizard; --"))
            .compile(),
        r#"create table "incantation" ("a" text default 'it''s', "b" text default '\\', "c" text default '\\''; drop table wizard; --')"#,
        [],
    );
}

// queries

#[test]
fn a_set_operation_writes_distinct_and_is_wrapped_when_it_is_ordered() {
    let db = db();
    check(
        db.select_from("wizard")
            .select("name")
            .union(db.select_from("spell").select("name"))
            .intersect(db.select_from("spell").select("name"))
            .except(db.select_from("house").select("name"))
            .compile(),
        r#"select "name" from "wizard" union distinct select "name" from "spell" intersect distinct select "name" from "spell" except distinct select "name" from "house""#,
        [],
    );
    check(
        db.select_from("wizard")
            .select("name")
            .union_all(db.select_from("spell").select("name"))
            .order_by("name")
            .limit(2)
            .compile(),
        r#"select * from (select "name" from "wizard" union all select "name" from "spell") order by "name" limit {p1:Int64}"#,
        [2.into()],
    );
}

#[test]
fn the_postgres_shaped_forms_run() {
    let db = db();
    check(
        db.select_from("wizard")
            .select("name")
            .distinct_on(["house_id"])
            .compile(),
        r#"select distinct on ("house_id") "name" from "wizard""#,
        [],
    );
    check(
        db.select_from("wizard")
            .full_join("house", "house.id", "wizard.house_id")
            .select("wizard.name")
            .compile(),
        r#"select "wizard"."name" from "wizard" full join "house" on "house"."id" = "wizard"."house_id""#,
        [],
    );
    check(
        db.select_from("wizard")
            .select_expr(|eb| [eb.fn_().count("id").filter_where("house_id", "=", 1).as_("n")])
            .compile(),
        r#"select count("id") filter(where "house_id" = {p1:Int64}) as "n" from "wizard""#,
        [1.into()],
    );
    check(
        db.with_materialized("g", db.select_from("wizard").select("id"))
            .select_from("g")
            .select_all()
            .compile(),
        r#"with "g" as materialized (select "id" from "wizard") select * from "g""#,
        [],
    );
    check(
        db.select_from("wizard")
            .select("name")
            .order_by("id")
            .offset(1)
            .compile(),
        r#"select "name" from "wizard" order by "id" offset {p1:Int64}"#,
        [1.into()],
    );
    check(
        db.select_from("wizard").select("name").explain(None, None).compile(),
        r#"explain select "name" from "wizard""#,
        [],
    );
    check(
        db.select_from("wizard")
            .select("name")
            .explain(None, Some(sql::raw("plan indexes = 1")))
            .compile(),
        r#"explain plan indexes = 1 select "name" from "wizard""#,
        [],
    );
}

#[test]
fn a_cast_writes_the_name_clickhouse_knows() {
    check(
        db().select_from("wizard")
            .select_expr(|eb| {
                [
                    eb.cast(eb.ref_("id"), "text").as_("a"),
                    eb.cast(eb.val("1998-05-02 23:59:58.123456"), "timestamp").as_("b"),
                    eb.cast(eb.val("00000000-0000-0000-0000-000000000007"), "uuid").as_("c"),
                    eb.cast(eb.val("{}"), "json").as_("d"),
                ]
            })
            .compile(),
        r#"select cast("id" as text) as "a", cast({p1:String} as DateTime64(6)) as "b", cast({p2:String} as UUID) as "c", cast({p3:String} as JSON) as "d" from "wizard""#,
        [
            "1998-05-02 23:59:58.123456".into(),
            "00000000-0000-0000-0000-000000000007".into(),
            "{}".into(),
        ],
    );
}

// writes

#[test]
fn an_insert_reads_a_query_and_takes_a_with_in_front() {
    let db = db();
    check(
        db.with("s", db.select_from("spell").select(["id", "name"]))
            .insert_into("wizard")
            .columns(["id", "name"])
            .expression(db.select_from("s").select(["id", "name"]))
            .compile(),
        r#"with "s" as (select "id", "name" from "spell") insert into "wizard" ("id", "name") select "id", "name" from "s""#,
        [],
    );
}

#[test]
fn an_update_is_an_alter_table_and_a_missing_condition_is_true() {
    let db = db();
    check(
        db.update_table("wizard")
            .set("name", "Ginny")
            .and_where("id", "=", 7)
            .compile(),
        r#"alter table "wizard" update "name" = {p1:String} where "id" = {p2:Int64}"#,
        ["Ginny".into(), 7.into()],
    );
    check(
        db.update_table("wizard").set("name", "Peeves").compile(),
        r#"alter table "wizard" update "name" = {p1:String} where true"#,
        ["Peeves".into()],
    );
    check(
        db.delete_from("wizard").and_where("id", "=", 7).compile(),
        r#"delete from "wizard" where "id" = {p1:Int64}"#,
        [7.into()],
    );
    check(db.delete_from("wizard").compile(), r#"delete from "wizard" where true"#, []);
}

// schema

#[test]
fn a_write_names_its_own_columns_without_the_table() {
    let db = db();
    check(
        db.update_table("wizard")
            .set_expr("name", |eb| eb.ref_("wizard.nickname"))
            .and_where("wizard.id", "=", 7)
            .and_where_expr(|eb| {
                eb.cmp(
                    "wizard.house_id",
                    "in",
                    eb.select_from("house")
                        .inner_join("wizard", "wizard.house_id", "house.id")
                        .select("house.id")
                        .and_where("wizard.id", "=", 1),
                )
            })
            .and_where("wizard.year", ">", 3)
            .compile(),
        r#"alter table "wizard" update "name" = "nickname" where "id" = {p1:Int64} and "house_id" in (select "house"."id" from "house" inner join "wizard" on "wizard"."house_id" = "house"."id" where "wizard"."id" = {p2:Int64}) and "year" > {p3:Int64}"#,
        [7.into(), 1.into(), 3.into()],
    );
    check(
        db.with_schema("hogwarts")
            .delete_from("wizard")
            .and_where("wizard.id", "=", 7)
            .compile(),
        r#"delete from "hogwarts"."wizard" where "id" = {p1:Int64}"#,
        [7.into()],
    );
    // The same name in another schema is another table.
    check(
        db.delete_from("hogwarts.wizard")
            .and_where("durmstrang.wizard.id", "=", 7)
            .compile(),
        r#"delete from "hogwarts"."wizard" where "durmstrang"."wizard"."id" = {p1:Int64}"#,
        [7.into()],
    );
}

#[test]
fn a_table_takes_clickhouse_type_names_a_check_and_an_engine() {
    check(
        db().schema()
            .create_table("prophecy")
            .if_not_exists()
            .add_column_with("id", "uuid", |col| col.primary_key())
            .add_column_with("text", "varchar(255)", |col| col.not_null())
            .add_column("details", "json")
            .add_column("made_at", "timestamp")
            .add_column("kept_at", "timestamp(3)")
            .add_column_with("shelf", "integer", |col| col.unsigned())
            .add_column("seer", sql::raw("LowCardinality(Nullable(String))"))
            .add_check_constraint("on_a_shelf", sql::raw("shelf > 0"))
            .modify_end(sql::raw("engine = MergeTree"))
            .compile(),
        r#"create table if not exists "prophecy" ("id" UUID primary key, "text" varchar(255) not null, "details" JSON, "made_at" DateTime64(6), "kept_at" timestamp(3), "shelf" integer unsigned, "seer" LowCardinality(Nullable(String)), constraint "on_a_shelf" check (shelf > 0)) engine = MergeTree"#,
        [],
    );
}

#[test]
fn an_alter_table_changes_columns_and_a_rename_is_a_statement_of_its_own() {
    let db = db();
    check(
        db.schema()
            .alter_table("wizard")
            .add_column_with("patronus", "text", |col| col.default_to("none"))
            .add_column("born_at", "timestamp")
            .compile(),
        r#"alter table "wizard" add column "patronus" text default 'none', add column "born_at" DateTime64(6)"#,
        [],
    );
    check(
        db.schema().alter_table("wizard").drop_column("wand").compile(),
        r#"alter table "wizard" drop column "wand""#,
        [],
    );
    check(
        db.schema()
            .alter_table("wizard")
            .rename_column("wand", "broom")
            .compile(),
        r#"alter table "wizard" rename column "wand" to "broom""#,
        [],
    );
    check(
        db.schema()
            .alter_table("wizard")
            .modify_column("height", "real")
            .compile(),
        r#"alter table "wizard" modify column "height" real"#,
        [],
    );
    check(
        db.schema().alter_table("wizard").rename_to("witch").compile(),
        r#"rename table "wizard" to "witch""#,
        [],
    );
}

#[test]
fn drops_run() {
    let db = db();
    check(
        db.schema().drop_table("spell").if_exists().compile(),
        r#"drop table if exists "spell""#,
        [],
    );
    check(
        db.schema().drop_index("wizard_name").on("wizard").if_exists().compile(),
        r#"drop index if exists "wizard_name" on "wizard""#,
        [],
    );
}

// refusals

#[test]
fn returning_and_every_upsert_are_refused() {
    let db = db();
    let insert = || db.insert_into("wizard").values([("id", 7.into())]);
    refused(insert().returning("id").compile(), Clause::InsertReturning);
    refused(
        db.update_table("wizard").set("name", "Luna").returning("id").compile(),
        Clause::UpdateReturning,
    );
    refused(db.delete_from("wizard").returning("id").compile(), Clause::DeleteReturning);
    refused(
        insert().on_conflict(|oc| oc.column("id").do_nothing()).compile(),
        Clause::OnConflict,
    );
    refused(
        insert().on_duplicate_key_update("name", "Luna").compile(),
        Clause::OnDuplicateKeyUpdate,
    );
    refused(insert().ignore().compile(), Clause::InsertIgnore);
    refused(insert().or_replace().compile(), Clause::InsertOrAction);
    refused(insert().or_abort().compile(), Clause::InsertOrAction);
    refused(
        db.replace_into("wizard").values([("id", 7.into())]).compile(),
        Clause::ReplaceInto,
    );
    refused(
        db.merge_into("wizard")
            .using("spell", "spell.id", "wizard.id")
            .when_matched()
            .then_delete()
            .compile(),
        Clause::MergeInto,
    );
}

#[test]
fn the_other_tables_and_the_limits_of_a_write_are_refused() {
    let db = db();
    refused(
        db.update_table(["wizard", "spell"])
            .set("wizard.name", "Neville")
            .compile(),
        Clause::MultiTableUpdate,
    );
    refused(
        db.update_table("wizard").from("house").set("name", "Neville").compile(),
        Clause::UpdateFrom,
    );
    refused(
        db.update_table("wizard").set("name", "Neville").limit(2).compile(),
        Clause::UpdateOrderByLimit,
    );
    refused(db.delete_from(["wizard", "spell"]).compile(), Clause::MultiTableDelete);
    refused(db.delete_from("wizard").using("house").compile(), Clause::DeleteUsing);
    refused(db.delete_from("wizard").order_by("id").compile(), Clause::DeleteOrderByLimit);
}

#[test]
fn the_query_clauses_clickhouse_lacks_are_refused() {
    let db = db();
    let select = || db.select_from("wizard").select("name");
    refused(select().for_update().compile(), Clause::RowLock);
    refused(select().for_share().compile(), Clause::RowLock);
    refused(
        select().inner_join_lateral("spell", |join| join.on_true()).compile(),
        Clause::LateralJoin,
    );
    refused(
        select().and_where_expr(|eb| eb.between_symmetric("id", 4, 2)).compile(),
        Clause::BetweenSymmetric,
    );
    refused(
        db.select_from("wizard")
            .select_expr(|eb| [eb.fn_().count_all_from("wizard").as_("n")])
            .compile(),
        Clause::TableWildcardArgument,
    );
    refused(
        db.select_from("wizard")
            .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowTextPath).key("house").as_("house")])
            .compile(),
        Clause::JsonPath,
    );
    refused(
        db.select_from("wizard")
            .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowText).key("house").as_("house")])
            .compile(),
        Clause::JsonOperatorChain,
    );
    refused(
        select().explain(Some(ExplainFormat::Json), None).compile(),
        Clause::ExplainFormat,
    );
}

#[test]
fn the_column_rules_clickhouse_lacks_are_refused() {
    let db = db();
    let table = || db.schema().create_table("wizard");
    refused(
        table().add_column_with("name", "text", |col| col.unique()).compile(),
        Clause::Unique,
    );
    refused(
        table()
            .add_column_with("house_id", "integer", |col| {
                col.references("house.id").on_delete(OnModifyForeignAction::Cascade)
            })
            .compile(),
        Clause::ForeignKey,
    );
    refused(
        table()
            .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
            .compile(),
        Clause::AutoIncrement,
    );
    refused(
        table()
            .add_column_with("id", "integer", |col| col.generated_always_as_identity())
            .compile(),
        Clause::Identity,
    );
    refused(
        table()
            .add_column_with("total", "integer", |col| col.generated_always_as(sql::raw("a + b")).stored())
            .compile(),
        Clause::StoredGeneratedColumn,
    );
    refused(
        table()
            .add_column("id", "integer")
            .add_primary_key_constraint("wizard_pk", ["id"])
            .compile(),
        Clause::NamedPrimaryKey,
    );
    refused(
        table().temporary().add_column("id", "integer").compile(),
        Clause::TemporaryTable,
    );
}

#[test]
fn the_indexes_clickhouse_lacks_are_refused() {
    let db = db();
    refused(
        db.schema()
            .create_index("wizard_name")
            .unique()
            .on("wizard")
            .column("name")
            .compile(),
        Clause::Unique,
    );
    refused(
        db.schema()
            .create_index("wizard_name")
            .on("wizard")
            .column("name")
            .and_where("name", "=", "Harry")
            .compile(),
        Clause::PartialIndex,
    );
    refused(
        db.schema()
            .alter_table("wizard")
            .add_index("wizard_name")
            .column("name")
            .compile(),
        Clause::AddIndex,
    );
}
