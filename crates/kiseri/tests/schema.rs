//! Kysely's `schema.test.ts`, for SQLite, Postgres, and MySQL: `ported 100 / skipped 47 of 147`.
//!
//! Where a rule differs from Kysely, the test asserts Kiseri's output: a text value written into the
//! SQL (a default, a partial-index condition) is `E'...'` on Postgres, and `on_delete`,
//! `on_update`, and `on_commit` take enums where Kysely takes strings. The `kiseri-sqlite` and
//! `kiseri-postgres` suites run these statements against real databases.
//!
//! Skipped, with the feature each waits for:
//!
//! - MySQL or MSSQL only (13): "should create a table with all data types" (MySQL and MSSQL),
//!   "should create a table with a unique constraints using expressions", "should create a
//!   temporary table" (MSSQL `##test`), "should create a table partitioned by country" (MySQL),
//!   "should create a table with an index" and its three variants ("using hash", "two indexes",
//!   "a composite index"; inline `index` clauses), "should drop a temporary table if it exists",
//!   "should rename multiple columns", "should add a unique constraint using expressions", and
//!   the alter-table `dropIndex` case "should drop an index".
//! - views, schemas, and types (32), which wait for the builders of views, schemas, and types:
//!   "should create a view", "should create a temporary view", "should create or replace a view",
//!   "should create a view if it doesn't exists", "should create a materialized view", the three
//!   "should refresh a materialized view" cases, the four "should drop a view" cases, the two
//!   "should create a schema" and four "should drop a schema" cases, "should create an enum
//!   type", the five "should drop a type" cases, and the eight "alter type" cases ("should rename
//!   type", "should set type's schema", "should rename enum value", and five "should add enum
//!   value" cases).
//! - the `$call` helper (2): "should create a table calling query builder functions" and "should
//!   alter a table calling query builder functions".

#[macro_use]
mod common;

use common::{
    expected, lines, refused, test_error, test_sql, test_sql_mysql, test_sql_mysql_error, test_sql_mysql_only,
    test_sql_postgres, test_sql_sqlite, test_sql_without_mysql,
};
use kiseri::Error;
use kiseri::operation_node::{OnCommitAction, OnModifyForeignAction};
use kiseri::query_compiler::Clause;
use kiseri::schema::{PrimaryKeyConstraintBuilder, UniqueConstraintBuilder};
use kiseri::sql::{self, AssertSqlSafe};

type PrimaryKeyOptions = fn(PrimaryKeyConstraintBuilder) -> PrimaryKeyConstraintBuilder;
type UniqueOptions = fn(UniqueConstraintBuilder) -> UniqueConstraintBuilder;

// create table

#[test]
fn should_create_a_table_with_all_data_types_postgres() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "serial", |col| col.primary_key())
                .add_column_with("b", "integer", |col| {
                    col.references("test.a")
                        .on_delete(OnModifyForeignAction::Cascade)
                        .on_update(OnModifyForeignAction::Restrict)
                        .check(sql::raw("b < a"))
                })
                .add_column("c", "varchar")
                .add_column("d", "varchar(10)")
                .add_column_with("e", "bigint", |col| col.unique().not_null())
                .add_column("f", "double precision")
                .add_column("g", "real")
                .add_column("h", "text")
                .add_column("i", sql::raw("varchar(123)"))
                .add_column("j", "numeric(6, 2)")
                .add_column("k", "decimal(8, 4)")
                .add_column_with("l", "boolean", |col| col.not_null().default_to(false))
                .add_column("m", "date")
                .add_column("n", "timestamptz")
                .add_column_with("o", "uuid", |col| col.default_to(sql::raw("gen_random_uuid()")))
                .add_column("p", "int2")
                .add_column("q", "int4")
                .add_column("r", "int8")
                .add_column_with("s", "double precision", |col| {
                    col.generated_always_as(sql::raw("f + g")).stored().not_null()
                })
                .add_column("t", "time(6)")
                .add_column("tz", "timetz(6)")
                .add_column_with("u", "timestamp(6)", |col| {
                    col.not_null().default_to(sql::raw("current_timestamp"))
                })
                .add_column("v", "timestamptz(6)")
                .add_column("w", "char(4)")
                .add_column("x", "char")
                .add_column("y", "bytea")
                .compile()
        },
        expected(
            lines(&[
                r#"create table "test""#,
                r#"("a" serial primary key,"#,
                r#""b" integer references "test" ("a") on delete cascade on update restrict check (b < a),"#,
                r#""c" varchar,"#,
                r#""d" varchar(10),"#,
                r#""e" bigint not null unique,"#,
                r#""f" double precision,"#,
                r#""g" real,"#,
                r#""h" text,"#,
                r#""i" varchar(123),"#,
                r#""j" numeric(6, 2),"#,
                r#""k" decimal(8, 4),"#,
                r#""l" boolean default false not null,"#,
                r#""m" date,"#,
                r#""n" timestamptz,"#,
                r#""o" uuid default gen_random_uuid(),"#,
                r#""p" int2,"#,
                r#""q" int4,"#,
                r#""r" int8,"#,
                r#""s" double precision generated always as (f + g) stored not null,"#,
                r#""t" time(6),"#,
                r#""tz" timetz(6),"#,
                r#""u" timestamp(6) default current_timestamp not null,"#,
                r#""v" timestamptz(6),"#,
                r#""w" char(4),"#,
                r#""x" char,"#,
                r#""y" bytea)"#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_all_data_types_sqlite() {
    test_sql_sqlite(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "integer", |col| col.primary_key().auto_increment().not_null())
                .add_column_with("b", "integer", |col| {
                    col.references("test.a")
                        .on_delete(OnModifyForeignAction::Cascade)
                        .on_update(OnModifyForeignAction::Restrict)
                        .check(sql::raw("b < a"))
                })
                .add_column("c", "varchar")
                .add_column("d", "varchar(10)")
                .add_column_with("e", "bigint", |col| col.unique().not_null())
                .add_column("f", "double precision")
                .add_column("g", "real")
                .add_column("h", "text")
                .add_column("i", sql::raw("varchar(123)"))
                .add_column("j", "numeric(6, 2)")
                .add_column("k", "decimal(8, 4)")
                .add_column_with("l", "boolean", |col| col.not_null().default_to(false))
                .add_column("m", "date")
                .add_column("n", "timestamptz")
                .add_column("o", "int2")
                .add_column("p", "int4")
                .add_column("q", "int8")
                .add_column_with("r", "double precision", |col| {
                    col.generated_always_as(sql::raw("f + g")).stored().not_null()
                })
                .add_column("s", "blob")
                .compile()
        },
        expected(
            lines(&[
                r#"create table "test""#,
                r#"("a" integer not null primary key autoincrement,"#,
                r#""b" integer references "test" ("a") on delete cascade on update restrict check (b < a),"#,
                r#""c" varchar,"#,
                r#""d" varchar(10),"#,
                r#""e" bigint not null unique,"#,
                r#""f" double precision,"#,
                r#""g" real,"#,
                r#""h" text,"#,
                r#""i" varchar(123),"#,
                r#""j" numeric(6, 2),"#,
                r#""k" decimal(8, 4),"#,
                r#""l" boolean default false not null,"#,
                r#""m" date,"#,
                r#""n" timestamptz,"#,
                r#""o" int2,"#,
                r#""p" int4,"#,
                r#""q" int8,"#,
                r#""r" double precision generated always as (f + g) stored not null,"#,
                r#""s" blob)"#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_unique_nulls_not_distinct_modifier_for_a_column() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "varchar(10)", |col| col.unique().nulls_not_distinct())
                .add_column("b", "varchar(20)")
                .compile()
        },
        expected(
            r#"create table "test" ("a" varchar(10) unique nulls not distinct, "b" varchar(20))"#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_unique_nulls_not_distinct_and_other_modifiers() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "integer", |col| {
                    col.check(sql::raw("a < 100"))
                        .nulls_not_distinct()
                        .unique()
                        .default_to(10)
                })
                .add_column("b", "varchar(20)")
                .compile()
        },
        expected(
            r#"create table "test" ("a" integer default 10 unique nulls not distinct check (a < 100), "b" varchar(20))"#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_a_unique_constraints() {
    let sql = r#"create table "test" ("a" varchar(255), "b" varchar(255), "c" varchar(255), constraint "a_b_unique" unique ("a", "b"), constraint "b_c_unique" unique ("b", "c"))"#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .add_column("a", "varchar(255)")
                .add_column("b", "varchar(255)")
                .add_column("c", "varchar(255)")
                .add_unique_constraint("a_b_unique", ["a", "b"])
                .add_unique_constraint("b_c_unique", ["b", "c"])
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_table_with_a_unique_constraint_and_nulls_not_distinct_option() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .add_column("a", "varchar(255)")
                .add_column("b", "varchar(255)")
                .add_unique_constraint_with("a_b_unique", ["a", "b"], |uc| uc.nulls_not_distinct())
                .compile()
        },
        expected(
            r#"create table "test" ("a" varchar(255), "b" varchar(255), constraint "a_b_unique" unique nulls not distinct ("a", "b"))"#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_deferrable_unique_constraints() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .add_column("a", "varchar(255)")
                .add_column("b", "varchar(255)")
                .add_unique_constraint_with("unique_1", ["a", "b"], |uc| uc.deferrable())
                .add_unique_constraint_with("unique_2", ["a", "b"], |uc| uc.not_deferrable())
                .add_unique_constraint_with("unique_3", ["a", "b"], |uc| uc.deferrable().initially_deferred())
                .add_unique_constraint_with("unique_4", ["a", "b"], |uc| uc.deferrable().initially_immediate())
                .compile()
        },
        expected(
            lines(&[
                r#"create table "test" ("a" varchar(255), "b" varchar(255),"#,
                r#"constraint "unique_1" unique ("a", "b") deferrable,"#,
                r#"constraint "unique_2" unique ("a", "b") not deferrable,"#,
                r#"constraint "unique_3" unique ("a", "b") deferrable initially deferred,"#,
                r#"constraint "unique_4" unique ("a", "b") deferrable initially immediate)"#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_check_constraints() {
    let sql = r#"create table "test" ("a" integer, "b" integer, "c" integer, constraint "check_a" check (a > 1), constraint "check_b" check (b < c))"#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .add_column("a", "integer")
                .add_column("b", "integer")
                .add_column("c", "integer")
                .add_check_constraint("check_a", sql::raw("a > 1"))
                .add_check_constraint("check_b", sql::raw("b < c"))
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_table_with_a_composite_primary_key_constraint() {
    let sql = r#"create table "test" ("a" integer, "b" integer, constraint "primary" primary key ("a", "b"))"#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .add_column("a", "integer")
                .add_column("b", "integer")
                .add_primary_key_constraint("primary", ["a", "b"])
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_table_with_primary_key_constraints_that_defer() {
    let cases: [(PrimaryKeyOptions, &str); 4] = [
        (|pk| pk.deferrable(), "deferrable"),
        (|pk| pk.not_deferrable(), "not deferrable"),
        (|pk| pk.deferrable().initially_deferred(), "deferrable initially deferred"),
        (|pk| pk.deferrable().initially_immediate(), "deferrable initially immediate"),
    ];
    for (build, suffix) in cases {
        test_sql_postgres(
            |db| {
                db.schema()
                    .create_table("test")
                    .add_column("a", "integer")
                    .add_primary_key_constraint_with("primary", ["a"], build)
                    .compile()
            },
            expected(
                format!(r#"create table "test" ("a" integer, constraint "primary" primary key ("a") {suffix})"#),
                params![],
            ),
        );
    }
}

#[test]
fn should_create_a_table_with_a_foreign_key_constraint() {
    let sql = r#"create table "test" ("a" integer, "b" integer, constraint "foreign_key" foreign key ("a", "b") references "test2" ("c", "d"))"#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .add_column("a", "integer")
                .add_column("b", "integer")
                .add_foreign_key_constraint("foreign_key", ["a", "b"], "test2", ["c", "d"])
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_table_with_deferrable_foreign_key_constraints() {
    let sql = lines(&[
        r#"create table "test" ("a" integer, "b" integer,"#,
        r#"constraint "foreign_key" foreign key ("a", "b") references "test2" ("c", "d") deferrable,"#,
        r#"constraint "foreign_key_2" foreign key ("a", "b") references "test2" ("c", "d") not deferrable,"#,
        r#"constraint "foreign_key_3" foreign key ("a", "b") references "test2" ("c", "d") deferrable initially deferred,"#,
        r#"constraint "foreign_key_4" foreign key ("a", "b") references "test2" ("c", "d") deferrable initially immediate)"#,
    ]);
    let build = |db: &kiseri::Kiseri| {
        db.schema()
            .create_table("test")
            .add_column("a", "integer")
            .add_column("b", "integer")
            .add_foreign_key_constraint_with("foreign_key", ["a", "b"], "test2", ["c", "d"], |fk| fk.deferrable())
            .add_foreign_key_constraint_with("foreign_key_2", ["a", "b"], "test2", ["c", "d"], |fk| fk.not_deferrable())
            .add_foreign_key_constraint_with("foreign_key_3", ["a", "b"], "test2", ["c", "d"], |fk| {
                fk.deferrable().initially_deferred()
            })
            .add_foreign_key_constraint_with("foreign_key_4", ["a", "b"], "test2", ["c", "d"], |fk| {
                fk.deferrable().initially_immediate()
            })
            .compile()
    };
    test_sql_without_mysql(build, expected(&sql, params![]), expected(&sql, params![]));
    test_sql_mysql_error(build, refused(Clause::Deferrable));
}

#[test]
fn should_support_schemas_in_foreign_key_target_table() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .add_column("a", "integer")
                .add_column("b", "integer")
                .add_foreign_key_constraint("foreign_key", ["a", "b"], "public.test2", ["c", "d"])
                .compile()
        },
        expected(
            r#"create table "test" ("a" integer, "b" integer, constraint "foreign_key" foreign key ("a", "b") references "public"."test2" ("c", "d"))"#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_a_foreign_key_constraint_that_has_an_on_update_statement() {
    let sql = r#"create table "test" ("a" integer, "b" integer, constraint "foreign_key" foreign key ("a", "b") references "test2" ("c", "d") on update cascade)"#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .add_column("a", "integer")
                .add_column("b", "integer")
                .add_foreign_key_constraint_with("foreign_key", ["a", "b"], "test2", ["c", "d"], |cb| {
                    cb.on_update(OnModifyForeignAction::Cascade)
                })
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_table_if_it_does_not_already_exist() {
    let sql = r#"create table if not exists "test" ("id" integer primary key)"#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .if_not_exists()
                .add_column_with("id", "integer", |col| col.primary_key())
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_temporary_table() {
    let sql = r#"create temporary table "test" ("id" integer primary key)"#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .temporary()
                .add_column_with("id", "integer", |col| col.primary_key())
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_table_with_as_expression() {
    let sql = r#"create table "test" as select "first_name", "last_name" from "person""#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .as_(db.select_from("person").select(["first_name", "last_name"]))
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_temporary_table_if_not_exists_with_as_expression() {
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .temporary()
                .if_not_exists()
                .as_(db.select_from("person").select(["first_name", "last_name"]).and_where(
                    "first_name",
                    "=",
                    "Hermione",
                ))
                .compile()
        },
        expected(
            r#"create temporary table if not exists "test" as select "first_name", "last_name" from "person" where "first_name" = $1"#,
            params!["Hermione"],
        ),
        expected(
            r#"create temporary table if not exists "test" as select "first_name", "last_name" from "person" where "first_name" = ?"#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_create_a_table_with_as_expression_and_raw_sql() {
    let sql = r#"create table "test" as select "first_name", "last_name" from "person""#;
    let build = |db: &kiseri::Kiseri| {
        db.schema()
            .create_table("test")
            .as_expr(sql::raw(r#"select "first_name", "last_name" from "person""#))
            .compile()
    };
    test_sql_without_mysql(build, expected(sql, params![]), expected(sql, params![]));
    test_sql_mysql(
        build,
        expected(
            r#"create table `test` as select "first_name", "last_name" from "person""#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_as_expression_and_ignore_add_column() {
    let sql = r#"create table "test" as select "first_name", "last_name" from "person""#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .as_(db.select_from("person").select(["first_name", "last_name"]))
                .add_column("first_name", "varchar(20)")
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_temporary_table_with_on_commit_statement() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .temporary()
                .add_column_with("id", "integer", |col| col.primary_key())
                .on_commit(OnCommitAction::Drop)
                .compile()
        },
        expected(
            r#"create temporary table "test" ("id" integer primary key) on commit drop"#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_temporary_table_with_on_commit_and_as_expression() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .temporary()
                .on_commit(OnCommitAction::Drop)
                .as_(db.select_from("person").select(["first_name", "last_name"]).and_where(
                    "first_name",
                    "=",
                    "Hermione",
                ))
                .compile()
        },
        expected(
            r#"create temporary table "test" on commit drop as select "first_name", "last_name" from "person" where "first_name" = $1"#,
            params!["Hermione"],
        ),
    );
}

#[test]
fn should_create_a_table_in_specific_schema() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("public.test")
                .add_column_with("id", "varchar(32)", |col| col.primary_key())
                .add_column_with("foreign_key", "varchar(32)", |col| col.references("public.test.id"))
                .compile()
        },
        expected(
            r#"create table "public"."test" ("id" varchar(32) primary key, "foreign_key" varchar(32) references "public"."test" ("id"))"#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_generated_identity() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("id", "integer", |col| col.generated_always_as_identity())
                .compile()
        },
        expected(r#"create table "test" ("id" integer generated always as identity)"#, params![]),
    );
}

#[test]
fn should_create_a_table_with_generated_identity_by_default() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("id", "integer", |col| col.generated_by_default_as_identity())
                .compile()
        },
        expected(
            r#"create table "test" ("id" integer generated by default as identity)"#,
            params![],
        ),
    );
}

#[test]
fn should_create_a_global_temporary_table() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .modify_front(sql::raw("global temporary"))
                .add_column_with("id", "integer", |col| col.primary_key())
                .add_column_with("first_name", "varchar(64)", |col| col.not_null())
                .add_column_with("last_name", "varchar(64)", |col| col.not_null())
                .compile()
        },
        expected(
            lines(&[
                r#"create global temporary table "test""#,
                r#"("id" integer primary key,"#,
                r#""first_name" varchar(64) not null,"#,
                r#""last_name" varchar(64) not null)"#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_partitioned_by_country() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("id", "integer", |col| col.not_null())
                .add_column_with("nickname", "varchar(64)", |col| col.not_null())
                .add_column_with("country", "varchar(2)", |col| col.not_null())
                .add_primary_key_constraint("test_pk", ["id", "country"])
                .modify_end(sql::raw(AssertSqlSafe(format!("partition by hash ({})", r#""country""#))))
                .compile()
        },
        expected(
            lines(&[
                r#"create table "test""#,
                r#"("id" integer not null,"#,
                r#""nickname" varchar(64) not null,"#,
                r#""country" varchar(2) not null,"#,
                r#"constraint "test_pk" primary key ("id", "country")) partition by hash ("country")"#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_create_a_strict_table() {
    test_sql_sqlite(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("id", "integer", |col| col.primary_key())
                .add_column_with("nickname", "text", |col| col.not_null())
                .add_column_with("country", "text", |col| col.not_null())
                .modify_end(sql::raw("strict"))
                .compile()
        },
        expected(
            lines(&[
                r#"create table "test""#,
                r#"("id" integer primary key,"#,
                r#""nickname" text not null,"#,
                r#""country" text not null) strict"#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_create_a_table_with_a_text_default() {
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("id", "integer", |col| col.not_null())
                .add_column_with("call_me", "varchar(10)", |col| col.default_to("maybe"))
                .compile()
        },
        expected(
            r#"create table "test" ("id" integer not null, "call_me" varchar(10) default E'maybe')"#,
            params![],
        ),
        expected(
            r#"create table "test" ("id" integer not null, "call_me" varchar(10) default 'maybe')"#,
            params![],
        ),
    );
}

#[test]
fn a_text_default_escapes_the_quote_and_the_backslash() {
    let build = |db: &kiseri::Kiseri| {
        db.schema()
            .create_table("spell")
            .add_column_with("incantation", "text", |col| col.default_to(r"it's \ done"))
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"create table "spell" ("incantation" text default E'it''s \\ done')"#,
            params![],
        ),
        expected(r#"create table "spell" ("incantation" text default 'it''s \ done')"#, params![]),
    );
    test_sql_mysql(
        build,
        expected(
            r#"create table `spell` (`incantation` text default 'it''s \\ done')"#,
            params![],
        ),
    );
}

// drop table

#[test]
fn should_drop_a_table() {
    let sql = r#"drop table "test""#;
    test_sql(
        |db| db.schema().drop_table("test").compile(),
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_drop_a_table_if_it_exists() {
    let sql = r#"drop table if exists "test""#;
    test_sql(
        |db| db.schema().drop_table("test").if_exists().compile(),
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_drop_a_table_cascade() {
    test_sql_postgres(
        |db| db.schema().drop_table("test").cascade().compile(),
        expected(r#"drop table "test" cascade"#, params![]),
    );
}

#[test]
fn should_drop_a_table_cascade_if_it_exists() {
    test_sql_postgres(
        |db| db.schema().drop_table("test").cascade().if_exists().compile(),
        expected(r#"drop table if exists "test" cascade"#, params![]),
    );
}

// create index

#[test]
fn should_create_an_index() {
    let sql = r#"create index "test_first_name_index" on "test" ("first_name")"#;
    test_sql(
        |db| {
            db.schema()
                .create_index("test_first_name_index")
                .on("test")
                .column("first_name")
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_an_index_if_not_exists() {
    let sql = r#"create index if not exists "test_first_name_index" on "test" ("first_name")"#;
    let build = |db: &kiseri::Kiseri| {
        db.schema()
            .create_index("test_first_name_index")
            .if_not_exists()
            .on("test")
            .column("first_name")
            .compile()
    };
    test_sql_without_mysql(build, expected(sql, params![]), expected(sql, params![]));
    test_sql_mysql_error(build, refused(Clause::CreateIndexIfNotExists));
}

#[test]
fn should_create_a_unique_index() {
    let sql = r#"create unique index "test_first_name_index" on "test" ("first_name")"#;
    test_sql(
        |db| {
            db.schema()
                .create_index("test_first_name_index")
                .unique()
                .on("test")
                .column("first_name")
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_an_index_with_a_type() {
    let build = |db: &kiseri::Kiseri| {
        db.schema()
            .create_index("test_first_name_index")
            .on("test")
            .using("hash")
            .column("first_name")
            .compile()
    };
    test_sql_postgres(
        build,
        expected(
            r#"create index "test_first_name_index" on "test" using hash ("first_name")"#,
            params![],
        ),
    );
    // MySQL writes the method before the table.
    test_sql_mysql(
        build,
        expected(
            r#"create index `test_first_name_index` using hash on `test` (`first_name`)"#,
            params![],
        ),
    );
}

#[test]
fn should_create_an_index_with_nulls_not_distinct_modifier() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_index("test_first_name_index")
                .on("test")
                .nulls_not_distinct()
                .column("first_name")
                .compile()
        },
        expected(
            r#"create index "test_first_name_index" on "test" ("first_name") nulls not distinct"#,
            params![],
        ),
    );
}

#[test]
fn should_create_an_index_with_nulls_not_distinct_and_other_modifiers() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_index("test_first_last_name_index")
                .nulls_not_distinct()
                .if_not_exists()
                .columns(["first_name", "last_name"])
                .using("btree")
                .unique()
                .and_where("first_name", "like", "test%")
                .on("test")
                .compile()
        },
        expected(
            concat!(
                r#"create unique index if not exists "test_first_last_name_index" on "test" "#,
                r#"using btree ("first_name", "last_name") nulls not distinct where "first_name" like E'test%'"#,
            ),
            params![],
        ),
    );
}

#[test]
fn should_create_an_index_for_multiple_columns() {
    let sql = r#"create index "test_name_index" on "test" ("first_name", "last_name")"#;
    test_sql(
        |db| {
            db.schema()
                .create_index("test_name_index")
                .on("test")
                .columns(["first_name", "last_name"])
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_an_index_for_an_expression() {
    let sql = r#"create index "test_first_name_index" on "test" ((first_name < 'Sami'))"#;
    test_sql(
        |db| {
            db.schema()
                .create_index("test_first_name_index")
                .on("test")
                .column_expr(sql::raw("(first_name < 'Sami')"))
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_sorted_index_single_column() {
    let sql = r#"create index "test_descending_first_name_index" on "test" ("first_name" desc)"#;
    test_sql(
        |db| {
            db.schema()
                .create_index("test_descending_first_name_index")
                .on("test")
                .column("first_name desc")
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_sorted_index_multi_column() {
    let sql = r#"create index "test_first_name_descending_last_name_index" on "test" ("first_name", "last_name" desc)"#;
    test_sql(
        |db| {
            db.schema()
                .create_index("test_first_name_descending_last_name_index")
                .on("test")
                .columns(["first_name", "last_name desc"])
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_create_a_partial_index_single_column() {
    let build = |db: &kiseri::Kiseri| {
        db.schema()
            .create_index("test_partial_index")
            .on("test")
            .column("first_name")
            .and_where("first_name", "=", "Sami")
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"create index "test_partial_index" on "test" ("first_name") where "first_name" = E'Sami'"#,
            params![],
        ),
        expected(
            r#"create index "test_partial_index" on "test" ("first_name") where "first_name" = 'Sami'"#,
            params![],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::PartialIndex));
}

#[test]
fn should_create_a_partial_index_multi_column_and() {
    let build = |db: &kiseri::Kiseri| {
        db.schema()
            .create_index("test_partial_index")
            .on("test")
            .columns(["first_name", "last_name"])
            .and_where_expr(|eb| eb.and([eb.cmp("first_name", "=", "Igal"), eb.cmp(sql::ref_("age"), ">=", 18)]))
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"create index "test_partial_index" on "test" ("first_name", "last_name") where ("first_name" = E'Igal' and "age" >= 18)"#,
            params![],
        ),
        expected(
            r#"create index "test_partial_index" on "test" ("first_name", "last_name") where ("first_name" = 'Igal' and "age" >= 18)"#,
            params![],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::PartialIndex));
}

#[test]
fn should_create_a_partial_index_multi_column_or() {
    let build = |db: &kiseri::Kiseri| {
        db.schema()
            .create_index("test_partial_index")
            .on("test")
            .columns(["first_name", "last_name"])
            .and_where_expr(|eb| eb.or([eb.cmp("first_name", "=", "Igal"), eb.cmp(sql::ref_("age"), ">=", 18)]))
            .compile()
    };
    test_sql_without_mysql(
        build,
        expected(
            r#"create index "test_partial_index" on "test" ("first_name", "last_name") where ("first_name" = E'Igal' or "age" >= 18)"#,
            params![],
        ),
        expected(
            r#"create index "test_partial_index" on "test" ("first_name", "last_name") where ("first_name" = 'Igal' or "age" >= 18)"#,
            params![],
        ),
    );
    test_sql_mysql_error(build, refused(Clause::PartialIndex));
}

// drop index

#[test]
fn should_drop_an_index() {
    let sql = r#"drop index "test_first_name_index""#;
    test_sql(
        |db| db.schema().drop_index("test_first_name_index").compile(),
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_drop_an_index_if_it_exists() {
    let sql = r#"drop index if exists "test_first_name_index""#;
    let build = |db: &kiseri::Kiseri| db.schema().drop_index("test_first_name_index").if_exists().compile();
    test_sql_without_mysql(build, expected(sql, params![]), expected(sql, params![]));
    test_sql_mysql_error(build, refused(Clause::DropIndexIfExists));
}

#[test]
fn should_drop_an_index_cascade() {
    test_sql_postgres(
        |db| db.schema().drop_index("test_first_name_index").cascade().compile(),
        expected(r#"drop index "test_first_name_index" cascade"#, params![]),
    );
}

#[test]
fn should_drop_an_index_cascade_if_it_exists() {
    test_sql_postgres(
        |db| {
            db.schema()
                .drop_index("test_first_name_index")
                .cascade()
                .if_exists()
                .compile()
        },
        expected(r#"drop index if exists "test_first_name_index" cascade"#, params![]),
    );
}

// alter table

#[test]
fn should_add_a_column() {
    let sql = r#"alter table "test" add column "date_col" date not null"#;
    test_sql(
        |db| {
            db.schema()
                .alter_table("test")
                .add_column_with("date_col", "date", |cb| cb.not_null())
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_add_a_column_with_unique_nulls_not_distinct_modifier() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_column_with("desc", "varchar(20)", |cb| cb.unique().nulls_not_distinct())
                .compile()
        },
        expected(
            r#"alter table "test" add column "desc" varchar(20) unique nulls not distinct"#,
            params![],
        ),
    );
}

#[test]
fn should_add_a_column_with_if_not_exists_modifier() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_column_with("desc", "varchar(20)", |cb| cb.if_not_exists())
                .compile()
        },
        expected(r#"alter table "test" add column if not exists "desc" varchar(20)"#, params![]),
    );
}

#[test]
fn should_add_a_unique_column() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_column_with("bool_col", "boolean", |cb| cb.not_null().unique())
                .compile()
        },
        expected(r#"alter table "test" add column "bool_col" boolean not null unique"#, params![]),
    );
}

#[test]
fn should_add_multiple_columns() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_column("another_col", "text")
                .add_column("yet_another_col", "integer")
                .compile()
        },
        expected(
            lines(&[
                r#"alter table "test""#,
                r#"add column "another_col" text,"#,
                r#"add column "yet_another_col" integer"#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_set_default_value() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .alter_column("varchar_col", |ac| ac.set_default("Lumos"))
                .compile()
        },
        expected(
            r#"alter table "test" alter column "varchar_col" set default E'Lumos'"#,
            params![],
        ),
    );
}

#[test]
fn should_drop_default_value() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .alter_column("varchar_col", |ac| ac.drop_default())
                .compile()
        },
        expected(r#"alter table "test" alter column "varchar_col" drop default"#, params![]),
    );
}

#[test]
fn should_set_column_data_type() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .alter_column("varchar_col", |ac| ac.set_data_type("text"))
                .compile()
        },
        expected(r#"alter table "test" alter column "varchar_col" type text"#, params![]),
    );
}

#[test]
fn should_set_column_data_type_from_expression() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .alter_column("varchar_col", |ac| ac.set_data_type(sql::raw("text")))
                .compile()
        },
        expected(r#"alter table "test" alter column "varchar_col" type text"#, params![]),
    );
}

#[test]
fn should_add_not_null_constraint_for_column() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .alter_column("varchar_col", |ac| ac.set_not_null())
                .compile()
        },
        expected(r#"alter table "test" alter column "varchar_col" set not null"#, params![]),
    );
}

#[test]
fn should_drop_not_null_constraint_for_column() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .alter_column("varchar_col", |ac| ac.drop_not_null())
                .compile()
        },
        expected(r#"alter table "test" alter column "varchar_col" drop not null"#, params![]),
    );
}

#[test]
fn should_alter_multiple_columns() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .alter_column("varchar_col", |ac| ac.set_default("Lumos"))
                .alter_column("integer_col", |ac| ac.set_default(5))
                .compile()
        },
        expected(
            lines(&[
                r#"alter table "test""#,
                r#"alter column "varchar_col" set default E'Lumos',"#,
                r#"alter column "integer_col" set default 5"#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_drop_a_column() {
    let sql = r#"alter table "test" drop column "varchar_col""#;
    test_sql(
        |db| db.schema().alter_table("test").drop_column("varchar_col").compile(),
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_drop_a_column_if_it_exists() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .drop_column_with("varchar_col", |col| col.if_exists())
                .compile()
        },
        expected(r#"alter table "test" drop column if exists "varchar_col""#, params![]),
    );
}

#[test]
fn should_drop_multiple_columns() {
    let sql = lines(&[
        r#"alter table "test""#,
        r#"drop column "varchar_col","#,
        r#"drop column "text_col""#,
    ]);
    test_sql(
        |db| {
            db.schema()
                .alter_table("test")
                .drop_column("varchar_col")
                .drop_column("text_col")
                .compile()
        },
        expected(&sql, params![]),
        expected(&sql, params![]),
    );
}

#[test]
fn should_drop_multiple_columns_if_it_exists() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .drop_column("varchar_col")
                .drop_column_with("not_exist_col", |col| col.if_exists())
                .drop_column("different_col")
                .compile()
        },
        expected(
            lines(&[
                r#"alter table "test""#,
                r#"drop column "varchar_col","#,
                r#"drop column if exists "not_exist_col","#,
                r#"drop column "different_col""#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_rename_a_table() {
    let sql = r#"alter table "test" rename to "test2""#;
    test_sql(
        |db| db.schema().alter_table("test").rename_to("test2").compile(),
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_set_a_tables_schema() {
    test_sql_postgres(
        |db| db.schema().alter_table("test").set_schema("public").compile(),
        expected(r#"alter table "test" set schema "public""#, params![]),
    );
}

#[test]
fn should_rename_a_column() {
    let sql = r#"alter table "test" rename column "varchar_col" to "text_col""#;
    test_sql(
        |db| {
            db.schema()
                .alter_table("test")
                .rename_column("varchar_col", "text_col")
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn should_alter_multiple_columns_in_various_ways() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_column("another_varchar_col", "varchar(255)")
                .alter_column("varchar_col", |ac| ac.set_default("Lumos"))
                .drop_column("integer_col")
                .compile()
        },
        expected(
            lines(&[
                r#"alter table "test""#,
                r#"add column "another_varchar_col" varchar(255),"#,
                r#"alter column "varchar_col" set default E'Lumos',"#,
                r#"drop column "integer_col""#,
            ]),
            params![],
        ),
    );
}

#[test]
fn should_add_a_unique_constraint() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_unique_constraint("some_constraint", ["varchar_col", "integer_col"])
                .compile()
        },
        expected(
            r#"alter table "test" add constraint "some_constraint" unique ("varchar_col", "integer_col")"#,
            params![],
        ),
    );
}

#[test]
fn should_add_a_unique_constraint_with_nulls_not_distinct_modifier() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_unique_constraint_with("varchar_col_constaint", ["varchar_col"], |uc| uc.nulls_not_distinct())
                .compile()
        },
        expected(
            r#"alter table "test" add constraint "varchar_col_constaint" unique nulls not distinct ("varchar_col")"#,
            params![],
        ),
    );
}

#[test]
fn should_add_unique_constraints_that_defer() {
    let cases: [(UniqueOptions, &str); 4] = [
        (|uc| uc.deferrable(), "deferrable"),
        (|uc| uc.not_deferrable(), "not deferrable"),
        (|uc| uc.deferrable().initially_deferred(), "deferrable initially deferred"),
        (|uc| uc.deferrable().initially_immediate(), "deferrable initially immediate"),
    ];
    for (build, suffix) in cases {
        test_sql_postgres(
            |db| {
                db.schema()
                    .alter_table("test")
                    .add_unique_constraint_with("some_constraint", ["varchar_col", "integer_col"], build)
                    .compile()
            },
            expected(
                format!(
                    r#"alter table "test" add constraint "some_constraint" unique ("varchar_col", "integer_col") {suffix}"#
                ),
                params![],
            ),
        );
    }
}

#[test]
fn should_add_a_check_constraint() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_check_constraint("some_constraint", sql::raw("integer_col > 0"))
                .compile()
        },
        expected(
            r#"alter table "test" add constraint "some_constraint" check (integer_col > 0)"#,
            params![],
        ),
    );
}

#[test]
fn should_add_a_foreign_key_constraint() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_foreign_key_constraint("some_constraint", ["integer_col", "varchar_col"], "test2", ["a", "b"])
                .compile()
        },
        expected(
            r#"alter table "test" add constraint "some_constraint" foreign key ("integer_col", "varchar_col") references "test2" ("a", "b")"#,
            params![],
        ),
    );
}

#[test]
fn should_add_a_foreign_key_constraint_with_on_delete_and_on_update() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_foreign_key_constraint("some_constraint", ["integer_col", "varchar_col"], "test2", ["a", "b"])
                .on_delete(OnModifyForeignAction::SetNull)
                .on_update(OnModifyForeignAction::Cascade)
                .compile()
        },
        expected(
            r#"alter table "test" add constraint "some_constraint" foreign key ("integer_col", "varchar_col") references "test2" ("a", "b") on delete set null on update cascade"#,
            params![],
        ),
    );
}

#[test]
fn should_add_a_deferrable_initially_deferred_foreign_key_constraint() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_foreign_key_constraint("some_constraint", ["integer_col", "varchar_col"], "test2", ["a", "b"])
                .deferrable()
                .initially_deferred()
                .compile()
        },
        expected(
            r#"alter table "test" add constraint "some_constraint" foreign key ("integer_col", "varchar_col") references "test2" ("a", "b") deferrable initially deferred"#,
            params![],
        ),
    );
}

#[test]
fn should_drop_a_foreign_key_constraint() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .drop_constraint("foreign_key_constraint")
                .compile()
        },
        expected(r#"alter table "test" drop constraint "foreign_key_constraint""#, params![]),
    );
}

#[test]
fn should_drop_a_constraint_if_it_exists_cascade_or_restrict() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .drop_constraint("foreign_key_constraint")
                .if_exists()
                .cascade()
                .compile()
        },
        expected(
            r#"alter table "test" drop constraint if exists "foreign_key_constraint" cascade"#,
            params![],
        ),
    );
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .drop_constraint("foreign_key_constraint")
                .restrict()
                .compile()
        },
        expected(
            r#"alter table "test" drop constraint "foreign_key_constraint" restrict"#,
            params![],
        ),
    );
}

#[test]
fn should_rename_a_foreign_key_constraint() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .rename_constraint("foreign_key_constraint", "new_foreign_key_constraint")
                .compile()
        },
        expected(
            r#"alter table "test" rename constraint "foreign_key_constraint" to "new_foreign_key_constraint""#,
            params![],
        ),
    );
}

#[test]
fn should_add_a_primary_key_constraint() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_primary_key_constraint("test_pkey", ["decimal_col"])
                .compile()
        },
        expected(
            r#"alter table "test" add constraint "test_pkey" primary key ("decimal_col")"#,
            params![],
        ),
    );
}

#[test]
fn should_add_a_deferrable_initially_deferred_primary_key_constraint() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_primary_key_constraint_with("test_pkey", ["decimal_col"], |pk| {
                    pk.deferrable().initially_deferred()
                })
                .compile()
        },
        expected(
            r#"alter table "test" add constraint "test_pkey" primary key ("decimal_col") deferrable initially deferred"#,
            params![],
        ),
    );
}

#[test]
fn should_add_a_primary_key_constraint_for_multiple_columns() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_primary_key_constraint("test_pkey", ["decimal_col", "smallint_col"])
                .compile()
        },
        expected(
            r#"alter table "test" add constraint "test_pkey" primary key ("decimal_col", "smallint_col")"#,
            params![],
        ),
    );
}

#[test]
fn should_parse_the_schema_from_table_name() {
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test_schema.test")
                .add_column("second_column", "text")
                .compile()
        },
        expected(r#"alter table "test_schema"."test" add column "second_column" text"#, params![]),
    );
}

// input errors the builders return from `compile()`

#[test]
fn a_data_type_outside_the_list_is_an_error() {
    for data_type in ["text; drop table wizard", "varchar(abc)", "Integer", "point"] {
        test_error(
            |db| db.schema().create_table("test").add_column("a", data_type).compile(),
            |error| matches!(error, Error::InvalidDataType { data_type: bad } if bad == data_type),
        );
    }
    test_error(
        |db| {
            db.schema()
                .alter_table("test")
                .alter_column("a", |ac| ac.set_data_type("point"))
                .compile()
        },
        |error| matches!(error, Error::InvalidDataType { .. }),
    );
}

#[test]
fn an_expression_is_the_escape_hatch_for_a_data_type() {
    let sql = r#"create table "test" ("a" int4range)"#;
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .add_column("a", sql::raw("int4range"))
                .compile()
        },
        expected(sql, params![]),
        expected(sql, params![]),
    );
}

#[test]
fn column_options_that_need_another_option_are_errors() {
    test_error(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "integer", |col| col.on_delete(OnModifyForeignAction::Cascade))
                .compile()
        },
        |error| matches!(error, Error::InvalidColumnDefinition { .. }),
    );
    test_error(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "integer", |col| col.stored())
                .compile()
        },
        |error| matches!(error, Error::InvalidColumnDefinition { .. }),
    );
}

#[test]
fn a_reference_needs_a_table_and_a_column() {
    test_error(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "integer", |col| col.references("a"))
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { reference } if reference == "a"),
    );
}

#[test]
fn a_default_without_a_literal_form_is_an_error() {
    test_error(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "text", |col| col.default_to(kiseri::Value::Bytes(vec![1])))
                .compile()
        },
        |error| matches!(error, Error::InvalidImmediateValue { .. }),
    );
    test_error(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "text", |col| col.default_to(vec!["a", "b"]))
                .compile()
        },
        |error| matches!(error, Error::InvalidImmediateValue { .. }),
    );
}

#[test]
fn an_index_column_direction_is_asc_or_desc() {
    test_error(
        |db| {
            db.schema()
                .create_index("test_index")
                .on("test")
                .column("first_name sideways")
                .compile()
        },
        |error| matches!(error, Error::InvalidOrderDirection { direction } if direction == "sideways"),
    );
}

#[test]
fn a_malformed_table_name_is_an_error() {
    test_error(
        |db| db.schema().create_table("a.b.c").add_column("a", "integer").compile(),
        |error| matches!(error, Error::InvalidReference { .. }),
    );
    test_error(
        |db| db.schema().alter_table("").rename_to("test2").compile(),
        |error| matches!(error, Error::InvalidReference { .. }),
    );
}

#[test]
fn an_index_where_with_a_list_of_values_is_an_error() {
    test_error(
        |db| {
            db.schema()
                .create_index("test_index")
                .on("test")
                .column("first_name")
                .and_where("first_name", "in", ["Harry", "Hermione"])
                .compile()
        },
        |error| matches!(error, Error::InvalidImmediateValue { .. }),
    );
}

#[test]
fn ddl_values_are_written_into_the_sql() {
    test_sql(
        |db| {
            db.schema()
                .create_table("test")
                .modify_front(sql::val(1))
                .add_column_with("a", "integer", |col| {
                    col.check(sql::val(100))
                        .generated_always_as(sql::val(1))
                        .modify_front(sql::val(2))
                        .modify_end(sql::val(3))
                })
                .add_check_constraint("check_a", sql::val(4))
                .modify_end(sql::val(5))
                .compile()
        },
        expected(
            r#"create 1 table "test" ("a" integer 2 generated always as (1) check (100) 3, constraint "check_a" check (4)) 5"#,
            params![],
        ),
        expected(
            r#"create 1 table "test" ("a" integer 2 generated always as (1) check (100) 3, constraint "check_a" check (4)) 5"#,
            params![],
        ),
    );
    test_sql_postgres(
        |db| {
            db.schema()
                .alter_table("test")
                .add_check_constraint("some_constraint", sql::val(0))
                .compile()
        },
        expected(r#"alter table "test" add constraint "some_constraint" check (0)"#, params![]),
    );
}

#[test]
fn a_ddl_list_of_values_is_an_error() {
    test_error(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("a", "integer", |col| col.check(sql::val(vec![1, 2])))
                .compile()
        },
        |error| matches!(error, Error::InvalidImmediateValue { .. }),
    );
    test_error(
        |db| {
            db.schema()
                .create_table("test")
                .add_check_constraint("check_a", sql::val(vec![1, 2]))
                .compile()
        },
        |error| matches!(error, Error::InvalidImmediateValue { .. }),
    );
    test_error(
        |db| {
            db.schema()
                .create_table("test")
                .modify_end(sql::val(vec![1, 2]))
                .add_column("a", "integer")
                .compile()
        },
        |error| matches!(error, Error::InvalidImmediateValue { .. }),
    );
}

#[test]
fn a_using_clause_is_a_literal_or_asserted_text() {
    test_sql_postgres(
        |db| {
            db.schema()
                .create_index("test_index")
                .on("test")
                .using(AssertSqlSafe(String::from("gin")))
                .column("name")
                .compile()
        },
        expected(r#"create index "test_index" on "test" using gin ("name")"#, params![]),
    );
}

#[test]
fn should_modify_the_data_type_of_a_column() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .modify_column("varchar_col", "text")
                .compile()
        },
        Clause::ModifyColumn,
        expected("alter table `test` modify column `varchar_col` text", params![]),
    );
}

#[test]
fn should_modify_a_column_and_add_a_not_null_constraint() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .modify_column_with("varchar_col", "varchar(255)", |cb| cb.not_null())
                .compile()
        },
        Clause::ModifyColumn,
        expected(
            "alter table `test` modify column `varchar_col` varchar(255) not null",
            params![],
        ),
    );
}

#[test]
fn should_modify_a_column_and_drop_its_not_null_constraint() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .modify_column_with("varchar_col", "varchar(255)", |cb| cb)
                .compile()
        },
        Clause::ModifyColumn,
        expected("alter table `test` modify column `varchar_col` varchar(255)", params![]),
    );
}

#[test]
fn should_modify_multiple_columns() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .modify_column("varchar_col", "varchar(255)")
                .modify_column("integer_col", "bigint")
                .compile()
        },
        Clause::ModifyColumn,
        expected(
            lines(&[
                "alter table `test`",
                "modify column `varchar_col` varchar(255),",
                "modify column `integer_col` bigint",
            ]),
            params![],
        ),
    );
}

#[test]
fn should_alter_multiple_columns_in_various_ways_with_modify_column() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .add_column("another_varchar_col", "varchar(255)")
                .alter_column("varchar_col", |ac| ac.set_default("Lumos"))
                .drop_column("integer_col")
                .rename_column("rename_me", "text_col")
                .modify_column("modify_me", "bigint")
                .compile()
        },
        Clause::ModifyColumn,
        expected(
            lines(&[
                "alter table `test`",
                "add column `another_varchar_col` varchar(255),",
                "alter column `varchar_col` set default 'Lumos',",
                "drop column `integer_col`,",
                "rename column `rename_me` to `text_col`,",
                "modify column `modify_me` bigint",
            ]),
            params![],
        ),
    );
}

#[test]
fn should_add_an_index() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .add_index("test_integer_col_index")
                .column("integer_col")
                .compile()
        },
        Clause::AddIndex,
        expected(
            "alter table `test` add index `test_integer_col_index` (`integer_col`)",
            params![],
        ),
    );
}

#[test]
fn should_add_a_unique_index() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .add_index("test_integer_col_index")
                .unique()
                .column("integer_col")
                .compile()
        },
        Clause::AddIndex,
        expected(
            "alter table `test` add unique index `test_integer_col_index` (`integer_col`)",
            params![],
        ),
    );
}

#[test]
fn should_add_an_index_for_multiple_columns() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .add_index("test_integer_varchar_col_index")
                .unique()
                .columns(["integer_col", "varchar_col"])
                .compile()
        },
        Clause::AddIndex,
        expected(
            "alter table `test` add unique index `test_integer_varchar_col_index` (`integer_col`, `varchar_col`)",
            params![],
        ),
    );
}

#[test]
fn should_add_an_index_for_an_expression() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .add_index("test_varchar_col_index")
                .column_expr(sql::raw("(varchar_col < 'Sami')"))
                .compile()
        },
        Clause::AddIndex,
        expected(
            "alter table `test` add index `test_varchar_col_index` ((varchar_col < 'Sami'))",
            params![],
        ),
    );
}

#[test]
fn should_add_a_sorted_index_on_one_column_and_on_several() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .add_index("test_integer_col_index")
                .column("integer_col desc")
                .compile()
        },
        Clause::AddIndex,
        expected(
            "alter table `test` add index `test_integer_col_index` (`integer_col` desc)",
            params![],
        ),
    );
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .add_index("test_integer_varchar_col_index")
                .columns(["integer_col desc", "varchar_col desc"])
                .compile()
        },
        Clause::AddIndex,
        expected(
            "alter table `test` add index `test_integer_varchar_col_index` (`integer_col` desc, `varchar_col` desc)",
            params![],
        ),
    );
}

#[test]
fn an_added_index_takes_a_type() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .add_index("test_first_name_index")
                .column("first_name")
                .using("hash")
                .compile()
        },
        Clause::AddIndex,
        expected(
            "alter table `test` add index `test_first_name_index` (`first_name`) using hash",
            params![],
        ),
    );
}

#[test]
fn an_added_index_rejects_a_direction_word_it_does_not_know() {
    test_error(
        |db| {
            db.schema()
                .alter_table("test")
                .add_index("test_integer_col_index")
                .column("integer_col sideways")
                .compile()
        },
        |error| matches!(error, Error::InvalidOrderDirection { .. }),
    );
}

#[test]
fn should_create_a_table_with_unsigned_columns_and_modifiers() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .create_table("test")
                .add_column_with("id", "integer", |col| col.primary_key())
                .add_column_with("first_name", "varchar(36)", |col| {
                    col.modify_front(sql::raw("collate utf8mb4_general_ci")).not_null()
                })
                .add_column_with("age", "integer", |col| {
                    col.unsigned()
                        .not_null()
                        .modify_end(sql::raw("comment 'it is not polite to ask a witch her age'"))
                })
                .add_column_with("d", "bigint", |col| col.unsigned().unique().not_null())
                .compile()
        },
        Clause::Unsigned,
        expected(
            lines(&[
                "create table `test`",
                "(`id` integer primary key,",
                "`first_name` varchar(36) collate utf8mb4_general_ci not null,",
                "`age` integer unsigned not null comment 'it is not polite to ask a witch her age',",
                "`d` bigint unsigned not null unique)",
            ]),
            params![],
        ),
    );
}

#[test]
fn an_unsigned_column_can_be_added_or_modified() {
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .add_column_with("age", "integer", |col| col.unsigned())
                .compile()
        },
        Clause::Unsigned,
        expected("alter table `test` add column `age` integer unsigned", params![]),
    );
    test_sql_mysql_only(
        |db| {
            db.schema()
                .alter_table("test")
                .modify_column_with("age", "integer", |col| col.unsigned().not_null())
                .compile()
        },
        // The alteration is checked first.
        Clause::ModifyColumn,
        expected("alter table `test` modify column `age` integer unsigned not null", params![]),
    );
}
