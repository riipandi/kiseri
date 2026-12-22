//! The SQL `MssqlDialect` compiles: the text and the parameters of each builder form SQL Server
//! runs, and the clauses it refuses. The same text was run on SQL Server 2022 with `sqlcmd`.

use kiseri::operation_node::OnModifyForeignAction;
use kiseri::query_compiler::Clause;
use kiseri::{CompiledQuery, Error, ExplainFormat, JsonOp, Kiseri, Result, Value, sql};
use kiseri_mssql::MssqlDialect;

fn db() -> Kiseri {
    Kiseri::new(MssqlDialect::compile_only())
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
            assert_eq!(dialect, "SQL Server");
        }
        Err(other) => panic!("unexpected error {other:?}"),
    }
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

#[test]
fn identifiers_take_brackets_and_values_bind_with_p_placeholders() {
    let (sql, parameters) = sql_of(
        db().select_from("wiz]ard")
            .select(["first]name", "it's", "a[b"])
            .and_where("house_id", "=", 1)
            .and_where("last_name", "=", "Granger")
            .compile(),
    );
    assert_eq!(
        sql,
        "select [first]]name], [it's], [a[b] from [wiz]]ard] where [house_id] = @P1 and [last_name] = @P2"
    );
    assert_eq!(parameters, [Value::I64(1), text("Granger")]);
}

#[test]
fn a_schema_qualified_table_and_an_alias_are_bracketed() {
    let (sql, _) = sql_of(
        db().select_from("hogwarts.wizard as w")
            .select(["w.first_name"])
            .compile(),
    );
    assert_eq!(sql, "select [w].[first_name] from [hogwarts].[wizard] as [w]");
}

#[test]
fn a_text_default_is_a_unicode_literal_that_doubles_the_quote_and_keeps_the_backslash() {
    let (sql, _) = sql_of(
        db().schema()
            .create_table("spell")
            .add_column_with("incantation", "varchar(64)", |col| col.default_to(r"\'; drop table spell; --"))
            .add_column_with("alive", "boolean", |col| col.default_to(true))
            .add_column_with("dead", "boolean", |col| col.default_to(false))
            .add_column_with("power", "double precision", |col| col.default_to(1.5))
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "create table [spell] ([incantation] varchar(64) default N'\\''; drop table spell; --', ",
            "[alive] bit default 1, [dead] bit default 0, [power] double precision default 1.5)"
        )
    );
}

// pagination

#[test]
fn limit_and_offset_are_offset_and_fetch() {
    let db = db();
    let (sql, parameters) = sql_of(
        db.select_from("wizard")
            .select("first_name")
            .order_by("first_name")
            .limit(5)
            .offset(10)
            .compile(),
    );
    assert_eq!(
        sql,
        "select [first_name] from [wizard] order by [first_name] offset @P1 rows fetch next @P2 rows only"
    );
    assert_eq!(parameters, [Value::I64(10), Value::I64(5)]);

    let (sql, parameters) = sql_of(db.select_from("wizard").select("first_name").limit(5).compile());
    assert_eq!(
        sql,
        "select [first_name] from [wizard] order by (select null) offset 0 rows fetch next @P1 rows only"
    );
    assert_eq!(parameters, [Value::I64(5)]);

    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select("first_name")
            .order_by("first_name")
            .offset(2)
            .compile(),
    );
    assert_eq!(sql, "select [first_name] from [wizard] order by [first_name] offset @P1 rows");
}

#[test]
fn a_limited_set_operation_or_distinct_select_orders_by_its_first_column() {
    let db = db();
    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select("first_name")
            .union(db.select_from("witch").select("first_name"))
            .limit(3)
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "select [first_name] from [wizard] union select [first_name] from [witch] ",
            "order by 1 offset 0 rows fetch next @P1 rows only"
        )
    );
    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select("house_id")
            .distinct()
            .limit(3)
            .compile(),
    );
    assert_eq!(
        sql,
        "select distinct [house_id] from [wizard] order by 1 offset 0 rows fetch next @P1 rows only"
    );
}

#[test]
fn a_limit_pages_a_set_operation_and_a_subquery() {
    let db = db();
    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select("first_name")
            .union_all(db.select_from("witch").select("first_name"))
            .order_by("first_name")
            .limit(3)
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "select [first_name] from [wizard] union all select [first_name] from [witch] ",
            "order by [first_name] offset 0 rows fetch next @P1 rows only"
        )
    );
    let (sql, _) = sql_of(
        db.select_from(db.select_from("wizard").select("first_name").limit(2).as_("w"))
            .select_all()
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "select * from (select [first_name] from [wizard] order by (select null) ",
            "offset 0 rows fetch next @P1 rows only) as [w]"
        )
    );
}

// output

#[test]
fn returning_is_an_output_in_t_sqls_place() {
    let db = db();
    let (sql, parameters) = sql_of(
        db.insert_into("wizard")
            .values([("first_name", "Luna".into()), ("last_name", "Lovegood".into())])
            .returning(["id", "first_name"])
            .compile(),
    );
    assert_eq!(
        sql,
        "insert into [wizard] ([first_name], [last_name]) output inserted.[id], inserted.[first_name] values (@P1, @P2)"
    );
    assert_eq!(parameters, [text("Luna"), text("Lovegood")]);

    let (sql, _) = sql_of(db.insert_into("house").default_values().returning_all().compile());
    assert_eq!(sql, "insert into [house] output inserted.* default values");

    let (sql, _) = sql_of(
        db.update_table("wizard")
            .set("house_id", 4)
            .and_where("first_name", "=", "Luna")
            .returning_all()
            .compile(),
    );
    assert_eq!(
        sql,
        "update [wizard] set [house_id] = @P1 output inserted.* where [first_name] = @P2"
    );

    let (sql, _) = sql_of(
        db.delete_from("wizard")
            .and_where("id", "=", 7)
            .returning("id")
            .compile(),
    );
    assert_eq!(sql, "delete from [wizard] output deleted.[id] where [id] = @P1");
}

#[test]
fn an_output_drops_the_table_qualifier_and_keeps_an_alias() {
    let db = db();
    let (sql, _) = sql_of(
        db.update_table("wizard")
            .from("house")
            .set_expr("house_id", |eb| eb.ref_("house.id"))
            .and_where_ref("house.name", "=", "wizard.house_name")
            .returning(["wizard.id", "house.name"])
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "update [wizard] set [house_id] = [house].[id] output inserted.[id], inserted.[name] ",
            "from [house] where [house].[name] = [wizard].[house_name]"
        )
    );
    let (sql, _) = sql_of(
        db.insert_into("wizard")
            .values([("first_name", "Luna".into())])
            .returning_expr(|eb| [eb.ref_("id").as_("wizard_id")])
            .compile(),
    );
    assert_eq!(
        sql,
        "insert into [wizard] ([first_name]) output inserted.[id] as [wizard_id] values (@P1)"
    );
}

// the other statement shapes

#[test]
fn a_recursive_with_has_no_recursive_keyword() {
    let db = db();
    let (sql, parameters) = sql_of(
        db.with_recursive(
            "ancestors(name, mentor)",
            db.select_from("mentor")
                .and_where("name", "=", "Harry")
                .select(["name", "mentor"])
                .union_all(
                    db.select_from("mentor")
                        .inner_join("ancestors", "mentor.name", "ancestors.mentor")
                        .select(["mentor.name", "mentor.mentor"]),
                ),
        )
        .select_from("ancestors")
        .select("name")
        .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "with [ancestors]([name], [mentor]) as (select [name], [mentor] from [mentor] where [name] = @P1 ",
            "union all select [mentor].[name], [mentor].[mentor] from [mentor] ",
            "inner join [ancestors] on [mentor].[name] = [ancestors].[mentor]) select [name] from [ancestors]"
        )
    );
    assert_eq!(parameters, [text("Harry")]);
}

#[test]
fn a_delete_using_is_a_second_from() {
    let db = db();
    let (sql, _) = sql_of(
        db.delete_from("wizard")
            .using("house")
            .and_where_ref("house.id", "=", "wizard.house_id")
            .compile(),
    );
    assert_eq!(
        sql,
        "delete from [wizard] from [house] where [house].[id] = [wizard].[house_id]"
    );
    let (sql, _) = sql_of(
        db.delete_from("wizard")
            .using("house")
            .and_where_ref("house.id", "=", "wizard.house_id")
            .returning("id")
            .compile(),
    );
    assert_eq!(
        sql,
        "delete from [wizard] output deleted.[id] from [house] where [house].[id] = [wizard].[house_id]"
    );
}

#[test]
fn an_update_from_runs() {
    let (sql, _) = sql_of(
        db().update_table("wizard")
            .from("house")
            .set_expr("house_id", |eb| eb.ref_("house.id"))
            .and_where_ref("house.name", "=", "wizard.house_name")
            .compile(),
    );
    assert_eq!(
        sql,
        "update [wizard] set [house_id] = [house].[id] from [house] where [house].[name] = [wizard].[house_name]"
    );
}

#[test]
fn a_merge_ends_with_a_semicolon() {
    let db = db();
    let (sql, _) = sql_of(
        db.merge_into("wizard")
            .using("owl", "owl.wizard_id", "wizard.id")
            .when_matched()
            .then_delete()
            .when_not_matched()
            .then_insert_values(|set| set.set("first_name", "Hedwig"))
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "merge into [wizard] using [owl] on [owl].[wizard_id] = [wizard].[id] when matched then delete ",
            "when not matched then insert ([first_name]) values (@P1);"
        )
    );
    let (sql, _) = sql_of(
        db.merge_into("wizard")
            .using("owl", "owl.wizard_id", "wizard.id")
            .when_matched()
            .then_update_set(|set| set.set("last_name", "Owl"))
            .returning("id")
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "merge into [wizard] using [owl] on [owl].[wizard_id] = [wizard].[id] ",
            "when matched then update set [last_name] = @P1 output inserted.[id];"
        )
    );
}

#[test]
fn the_forms_t_sql_shares_run_as_written() {
    let db = db();
    let (sql, _) = sql_of(
        db.select_from("wizard")
            .full_join("house", "house.id", "wizard.house_id")
            .left_join("owl", "owl.wizard_id", "wizard.id")
            .select_all()
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "select * from [wizard] full join [house] on [house].[id] = [wizard].[house_id] ",
            "left join [owl] on [owl].[wizard_id] = [wizard].[id]"
        )
    );
    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select("first_name")
            .intersect(db.select_from("witch").select("first_name"))
            .compile(),
    );
    assert_eq!(
        sql,
        "select [first_name] from [wizard] intersect select [first_name] from [witch]"
    );
    let (sql, _) = sql_of(
        db.with("g", db.select_from("wizard").select("id"))
            .select_from("g")
            .select_all()
            .compile(),
    );
    assert_eq!(sql, "with [g] as (select [id] from [wizard]) select * from [g]");
    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select_expr(|eb| [eb.fn_().count_all().as_("n"), eb.fn_().sum("house_id").as_("total")])
            .compile(),
    );
    assert_eq!(sql, "select count(*) as [n], sum([house_id]) as [total] from [wizard]");
    let (sql, _) = sql_of(
        db.select_from("wizard")
            .select("id")
            .and_where("house_id", "is", None::<i64>)
            .compile(),
    );
    assert_eq!(sql, "select [id] from [wizard] where [house_id] is null");
}

#[test]
fn an_empty_in_list_and_a_null_comparison_are_rewritten_as_on_other_dialects() {
    let (sql, parameters) = sql_of(
        db().select_from("wizard")
            .select("id")
            .and_where("id", "in", Vec::<i64>::new())
            .and_where("house_id", "=", Value::Null)
            .compile(),
    );
    assert_eq!(sql, "select [id] from [wizard] where 1 = 0 and [house_id] is null");
    assert!(parameters.is_empty());
}

#[test]
fn a_cast_names_t_sql_types() {
    let (sql, _) = sql_of(
        db().select_from("wizard")
            .select_expr(|eb| {
                [
                    eb.cast("id", "text").as_("a"),
                    eb.cast("id", "integer").as_("b"),
                    eb.cast("born", "timestamp").as_("c"),
                    eb.cast("alive", "boolean").as_("d"),
                ]
            })
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "select cast([id] as nvarchar(max)) as [a], cast([id] as integer) as [b], ",
            "cast([born] as datetime2) as [c], cast([alive] as bit) as [d] from [wizard]"
        )
    );
}

// DDL

#[test]
fn create_table_maps_portable_types_and_writes_identity() {
    let (sql, _) = sql_of(
        db().schema()
            .create_table("wizard")
            .add_column_with("id", "integer", |col| col.primary_key().auto_increment())
            .add_column_with("alive", "boolean", |col| col.not_null().default_to(true))
            .add_column("token", "uuid")
            .add_column("bio", "text")
            .add_column("profile", "json")
            .add_column("born", "timestamp")
            .add_column("born_precise", "timestamp(3)")
            .add_column("joined", "timestamptz")
            .add_column("joined_precise", "timestamptz(2)")
            .add_column("name", "nvarchar(255)")
            .add_column("notes", "nvarchar(max)")
            .add_column("scrolls", "varchar(max)")
            .add_column("flag", "bit")
            .add_column("owl", "uniqueidentifier")
            .add_column("seen", "datetimeoffset(3)")
            .add_column("updated", "datetime2")
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "create table [wizard] ([id] integer primary key identity, [alive] bit default 1 not null, ",
            "[token] uniqueidentifier, [bio] nvarchar(max), [profile] nvarchar(max), [born] datetime2, ",
            "[born_precise] datetime2(3), [joined] datetimeoffset, [joined_precise] datetimeoffset(2), ",
            "[name] nvarchar(255), [notes] nvarchar(max), [scrolls] varchar(max), [flag] bit, ",
            "[owl] uniqueidentifier, [seen] datetimeoffset(3), [updated] datetime2)"
        )
    );
}

#[test]
fn constraints_and_foreign_key_actions_run() {
    let (sql, _) = sql_of(
        db().schema()
            .create_table("wizard")
            .add_column_with("id", "integer", |col| col.primary_key())
            .add_column_with("house_id", "integer", |col| {
                col.references("house.id")
                    .on_delete(OnModifyForeignAction::Cascade)
                    .on_update(OnModifyForeignAction::NoAction)
            })
            .add_column_with("name", "nvarchar(255)", |col| col.not_null().unique())
            .compile(),
    );
    assert_eq!(
        sql,
        concat!(
            "create table [wizard] ([id] integer primary key, ",
            "[house_id] integer references [house] ([id]) on delete cascade on update no action, ",
            "[name] nvarchar(255) not null unique)"
        )
    );
}

#[test]
fn create_index_and_drop_index_run() {
    let db = db();
    let (sql, _) = sql_of(
        db.schema()
            .create_index("wizard_name_index")
            .unique()
            .on("wizard")
            .columns(["last_name", "first_name"])
            .compile(),
    );
    assert_eq!(
        sql,
        "create unique index [wizard_name_index] on [wizard] ([last_name], [first_name])"
    );
    let (sql, _) = sql_of(
        db.schema()
            .create_index("wizard_house_index")
            .on("wizard")
            .column("house_id")
            .and_where("house_id", "is not", Value::Null)
            .compile(),
    );
    assert_eq!(
        sql,
        "create index [wizard_house_index] on [wizard] ([house_id]) where [house_id] is not null"
    );
    let (sql, _) = sql_of(
        db.schema()
            .drop_index("wizard_name_index")
            .if_exists()
            .on("wizard")
            .compile(),
    );
    assert_eq!(sql, "drop index if exists [wizard_name_index] on [wizard]");
    let (sql, _) = sql_of(db.schema().drop_table("wizard").if_exists().compile());
    assert_eq!(sql, "drop table if exists [wizard]");
}

#[test]
fn alter_table_writes_add_once_and_alter_column_without_type() {
    let db = db();
    let (sql, _) = sql_of(
        db.schema()
            .alter_table("wizard")
            .add_column("patronus", "nvarchar(50)")
            .add_column_with("wand", "text", |col| col.default_to("holly"))
            .compile(),
    );
    assert_eq!(
        sql,
        "alter table [wizard] add [patronus] nvarchar(50), [wand] nvarchar(max) default N'holly'"
    );
    let (sql, _) = sql_of(
        db.schema()
            .alter_table("wizard")
            .alter_column("wand", |col| col.set_data_type("nvarchar(100)"))
            .compile(),
    );
    assert_eq!(sql, "alter table [wizard] alter column [wand] nvarchar(100)");
    let (sql, _) = sql_of(db.schema().alter_table("wizard").drop_column("wand").compile());
    assert_eq!(sql, "alter table [wizard] drop column [wand]");
    let (sql, _) = sql_of(
        db.schema()
            .alter_table("wizard")
            .add_foreign_key_constraint("wizard_house", ["house_id"], "house", ["id"])
            .compile(),
    );
    assert_eq!(
        sql,
        "alter table [wizard] add constraint [wizard_house] foreign key ([house_id]) references [house] ([id])"
    );
}

// refusals

#[test]
fn upserts_and_the_other_dialects_write_forms_are_refused() {
    let db = db();
    let insert = || db.insert_into("wizard").values([("first_name", "Harry".into())]);
    refused(
        insert()
            .on_conflict(|oc| oc.column("first_name").do_nothing())
            .compile(),
        Clause::OnConflict,
    );
    refused(
        db.insert_into("house")
            .values([("name", "Gryffindor".into())])
            .on_conflict(|oc| oc.constraint("house_name_key").do_nothing())
            .compile(),
        Clause::OnConflict,
    );
    refused(insert().ignore().compile(), Clause::InsertIgnore);
    refused(
        insert().on_duplicate_key_update("house_id", 4).compile(),
        Clause::OnDuplicateKeyUpdate,
    );
    refused(
        db.replace_into("wizard").values([("id", 15.into())]).compile(),
        Clause::ReplaceInto,
    );
    refused(insert().or_ignore().compile(), Clause::InsertOrAction);
    refused(insert().or_replace().compile(), Clause::InsertOrAction);
}

#[test]
fn row_locks_are_refused() {
    let db = db();
    let select = || db.select_from("wizard").select_all();
    refused(select().for_update().compile(), Clause::RowLock);
    refused(select().for_update().skip_locked().compile(), Clause::RowLock);
    refused(select().for_share().compile(), Clause::RowLock);
    refused(select().for_no_key_update().compile(), Clause::RowLock);
}

#[test]
fn the_select_forms_t_sql_lacks_are_refused() {
    let db = db();
    refused(
        db.select_from("wizard")
            .select("first_name")
            .distinct_on(["house_id"])
            .compile(),
        Clause::DistinctOn,
    );
    refused(
        db.select_from("wizard")
            .select("first_name")
            .and_where_expr(|eb| eb.between_symmetric("house_id", 4, 2))
            .compile(),
        Clause::BetweenSymmetric,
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
            .intersect_all(db.select_from("witch").select("first_name"))
            .compile(),
        Clause::IntersectAll,
    );
    refused(
        db.select_from("wizard")
            .select("first_name")
            .except_all(db.select_from("witch").select("first_name"))
            .compile(),
        Clause::ExceptAll,
    );
    refused(
        db.select_from("wizard")
            .select_all()
            .explain(Some(ExplainFormat::Json), None)
            .compile(),
        Clause::ExplainFormat,
    );
    refused(
        db.select_from("wizard_metadata")
            .select_expr(|eb| {
                [eb.ref_json("profile", JsonOp::ArrowText)
                    .key("auth")
                    .key("roles")
                    .as_("roles")]
            })
            .compile(),
        Clause::JsonOperatorChain,
    );
    refused(
        db.select_from("wizard_metadata")
            .select_expr(|eb| [eb.ref_json("profile", JsonOp::ArrowTextPath).key("auth").as_("auth")])
            .compile(),
        Clause::JsonPath,
    );
}

#[test]
fn a_lateral_join_is_refused() {
    refused(
        db().select_from("wizard")
            .inner_join_lateral("owl", |join| join.on_true())
            .select_all()
            .compile(),
        Clause::LateralJoin,
    );
}

#[test]
fn update_and_delete_forms_t_sql_lacks_are_refused() {
    let db = db();
    refused(
        db.update_table("wizard").set("first_name", "Harry").limit(2).compile(),
        Clause::UpdateOrderByLimit,
    );
    refused(db.delete_from("wizard").order_by("id").compile(), Clause::DeleteOrderByLimit);
    refused(
        db.update_table(["wizard", "spell"])
            .set("wizard.first_name", "Neville")
            .and_where_ref("wizard.id", "=", "spell.wizard_id")
            .compile(),
        Clause::MultiTableUpdate,
    );
    refused(
        db.delete_from(["wizard", "spell"])
            .using("wizard")
            .inner_join("spell", "spell.wizard_id", "wizard.id")
            .compile(),
        Clause::MultiTableDelete,
    );
}

#[test]
fn the_ddl_forms_t_sql_lacks_are_refused() {
    let db = db();
    refused(
        db.schema()
            .create_table("wizard")
            .if_not_exists()
            .add_column("id", "integer")
            .compile(),
        Clause::CreateTableIfNotExists,
    );
    refused(
        db.schema()
            .create_index("wizard_name_index")
            .if_not_exists()
            .on("wizard")
            .column("name")
            .compile(),
        Clause::CreateIndexIfNotExists,
    );
    refused(
        db.schema()
            .create_table("owl")
            .add_column_with("age", "integer", |col| col.unsigned())
            .compile(),
        Clause::Unsigned,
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
            .create_table("wizard")
            .add_column_with("id", "bigint", |col| col.generated_always_as_identity())
            .compile(),
        Clause::Identity,
    );
    refused(
        db.schema()
            .create_table("artifact")
            .add_column_with("total", "integer", |col| col.generated_always_as(sql::raw("a + b")).stored())
            .compile(),
        Clause::StoredGeneratedColumn,
    );
    refused(
        db.schema()
            .alter_table("wizard")
            .modify_column_with("first_name", "varchar(255)", |col| col.not_null())
            .compile(),
        Clause::ModifyColumn,
    );
    refused(
        db.schema()
            .alter_table("wizard")
            .add_index("wizard_house_index")
            .column("house_id")
            .compile(),
        Clause::AddIndex,
    );
}

#[test]
fn an_immediate_with_no_literal_form_is_an_error() {
    let result = db()
        .schema()
        .create_table("spell")
        .add_column_with("blob", "varbinary(8)", |col| col.default_to(vec![1u8, 2]))
        .compile();
    assert!(matches!(result, Err(Error::InvalidImmediateValue { .. })), "{result:?}");
}

#[test]
fn the_adapter_says_what_sql_server_supports() {
    use kiseri::dialect::{Dialect, SavepointCommand};
    let adapter = MssqlDialect::compile_only().create_adapter();
    assert!(adapter.supports_returning());
    assert!(adapter.supports_transactional_ddl());
    assert!(adapter.supports_savepoints());
    assert!(adapter.supports_isolation_levels());
    assert!(!adapter.supports_create_if_not_exists());
    assert_eq!(adapter.current_schema_query(), "select schema_name() as [schema]");
    assert_eq!(adapter.savepoint_statements(SavepointCommand::Create), ["save transaction "]);
    assert_eq!(
        adapter.savepoint_statements(SavepointCommand::RollbackTo),
        ["rollback transaction ", "save transaction "]
    );
    assert!(adapter.savepoint_statements(SavepointCommand::Release).is_empty());
}
