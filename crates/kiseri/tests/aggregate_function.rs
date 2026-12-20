//! Kysely's `aggregate-function.test.ts`, for SQLite and Postgres: `ported 19 / skipped 3 of 22`.
//!
//! Kysely runs each test that takes a `funcName` once for `avg`, `count`, `max`, `min`, and `sum`;
//! every such test here loops over the same five. A Kysely test builds each query twice, once from
//! `db.fn` (`db.fn_()`) and once from the `eb` of a select callback (`eb.fn_()`), and so do these.
//! Kysely writes
//! `sql.lit(',')` for a text literal, which the `sql::lit` helper here does not write (it takes
//! numbers, booleans, and null), so those tests use `sql::raw("','")`. A placeholder is `@1`,
//! `@2` in the SQL template and becomes `$1` for Postgres and `?` for SQLite. Kysely's `person` is
//! `wizard`, `gender` is `house_id`, and `middle_name` is `year`.
//!
//! Skipped, with the feature each waits for:
//!
//! - dynamic references (`db.dynamic.ref`): "... and a dynamic reference in select clause", "...
//!   in having clause", "... in order by clause"
//!
//! Kysely runs `count(table.*)` on Postgres only and `within group` on Postgres and MSSQL, so
//! SQLite is checked for the error it returns instead.

#[macro_use]
mod common;

use common::{
    dialects, expected, lines, refused, test_error, test_sql, test_sql_mysql_error, test_sql_postgres,
    test_sql_without_mysql,
};
use kiseri::query_builder::{AggregateFunctionBuilder, FunctionModule};
use kiseri::query_compiler::Clause;
use kiseri::{Error, sql};

const FUNCTIONS: [&str; 5] = ["avg", "count", "max", "min", "sum"];

fn aggregate(module: FunctionModule, name: &str, column: &str) -> AggregateFunctionBuilder {
    match name {
        "avg" => module.avg(column),
        "count" => module.count(column),
        "max" => module.max(column),
        "min" => module.min(column),
        "sum" => module.sum(column),
        _ => unreachable!("not an aggregate function of the module"),
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_in_the_select_clause() {
    for name in FUNCTIONS {
        let text =
            format!(r#"select {name}("id") as "{name}", {name}("wizard"."id") as "another_{name}" from "wizard""#);
        test_sql(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| {
                        [
                            aggregate(db.fn_(), name, "id").as_(name),
                            aggregate(eb.fn_(), name, "wizard.id").as_(&format!("another_{name}")),
                        ]
                    })
                    .compile()
            },
            expected(&text, params![]),
            expected(&text, params![]),
        );
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_distinct_column_in_the_select_clause() {
    for name in FUNCTIONS {
        let text = format!(
            r#"select {name}(distinct "id") as "{name}", {name}(distinct "wizard"."id") as "another_{name}" from "wizard""#
        );
        test_sql(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| {
                        [
                            aggregate(db.fn_(), name, "id").distinct().as_(name),
                            aggregate(eb.fn_(), name, "wizard.id")
                                .distinct()
                                .as_(&format!("another_{name}")),
                        ]
                    })
                    .compile()
            },
            expected(&text, params![]),
            expected(&text, params![]),
        );
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_over_in_the_select_clause() {
    for name in FUNCTIONS {
        let text = format!(
            r#"select {name}("id") over() as "{name}", {name}("wizard"."id") over() as "another_{name}" from "wizard""#
        );
        test_sql(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| {
                        [
                            aggregate(db.fn_(), name, "id").over(|over| over).as_(name),
                            aggregate(eb.fn_(), name, "wizard.id")
                                .over(|over| over)
                                .as_(&format!("another_{name}")),
                        ]
                    })
                    .compile()
            },
            expected(&text, params![]),
            expected(&text, params![]),
        );
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_over_partition_by_in_the_select_clause() {
    for name in FUNCTIONS {
        let text = lines(&[
            &format!(r#"select {name}("id") over(partition by "first_name") as "{name}","#),
            &format!(
                r#"{name}("wizard"."id") over(partition by "wizard"."first_name") as "another_{name}" from "wizard""#
            ),
        ]);
        test_sql(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| {
                        [
                            aggregate(db.fn_(), name, "id")
                                .over(|over| over.partition_by(["first_name"]))
                                .as_(name),
                            aggregate(eb.fn_(), name, "wizard.id")
                                .over(|over| over.partition_by("wizard.first_name"))
                                .as_(&format!("another_{name}")),
                        ]
                    })
                    .compile()
            },
            expected(&text, params![]),
            expected(&text, params![]),
        );
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_over_order_by_in_the_select_clause() {
    for name in FUNCTIONS {
        let text = lines(&[
            &format!(r#"select {name}("id") over(order by "last_name" asc, "first_name" asc) as "{name}","#),
            &format!(
                r#"{name}("wizard"."id") over(order by "wizard"."last_name" desc, "wizard"."first_name" desc) as "another_{name}""#
            ),
            r#"from "wizard""#,
        ]);
        test_sql(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| {
                        [
                            aggregate(db.fn_(), name, "id")
                                .over(|over| over.order_by(("last_name", "asc")).order_by(("first_name", "asc")))
                                .as_(name),
                            aggregate(eb.fn_(), name, "wizard.id")
                                .over(|over| {
                                    over.order_by(("wizard.last_name", "desc"))
                                        .order_by(("wizard.first_name", "desc"))
                                })
                                .as_(&format!("another_{name}")),
                        ]
                    })
                    .compile()
            },
            expected(&text, params![]),
            expected(&text, params![]),
        );
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_over_partition_by_and_order_by_in_the_select_clause() {
    for name in FUNCTIONS {
        let text = lines(&[
            &format!(
                r#"select {name}("id") over(partition by "house_id" order by "last_name" asc, "first_name" asc) as "{name}","#
            ),
            &format!(
                r#"{name}("wizard"."id") over(partition by "wizard"."house_id" order by "wizard"."last_name" desc, "wizard"."first_name" desc) as "another_{name}""#
            ),
            r#"from "wizard""#,
        ]);
        test_sql(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| {
                        [
                            aggregate(db.fn_(), name, "id")
                                .over(|over| {
                                    over.partition_by(["house_id"])
                                        .order_by(("last_name", "asc"))
                                        .order_by(("first_name", "asc"))
                                })
                                .as_(name),
                            aggregate(eb.fn_(), name, "wizard.id")
                                .over(|over| {
                                    over.partition_by("wizard.house_id")
                                        .order_by(("wizard.last_name", "desc"))
                                        .order_by(("wizard.first_name", "desc"))
                                })
                                .as_(&format!("another_{name}")),
                        ]
                    })
                    .compile()
            },
            expected(&text, params![]),
            expected(&text, params![]),
        );
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_in_the_having_clause() {
    for name in FUNCTIONS {
        let (postgres, sqlite) = dialects(&lines(&[
            r#"select "wizard"."year" from "wizard" group by "wizard"."year""#,
            &format!(r#"having {name}("wizard"."year") >= @1"#),
        ]));
        test_sql(
            |db| {
                db.select_from("wizard")
                    .select(["wizard.year"])
                    .group_by(["wizard.year"])
                    .having(aggregate(db.fn_(), name, "wizard.year"), ">=", 3)
                    .compile()
            },
            expected(&postgres, params![3]),
            expected(&sqlite, params![3]),
        );
        test_sql(
            |db| {
                db.select_from("wizard")
                    .select(["wizard.year"])
                    .group_by(["wizard.year"])
                    .having_expr(|eb| eb.cmp(aggregate(eb.fn_(), name, "wizard.year"), ">=", 3))
                    .compile()
            },
            expected(&postgres, params![3]),
            expected(&sqlite, params![3]),
        );
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_in_the_order_by_clause() {
    for name in FUNCTIONS {
        let text = lines(&[
            r#"select "wizard"."year" from "wizard" group by "wizard"."year""#,
            &format!(r#"order by {name}("wizard"."year") desc"#),
        ]);
        test_sql(
            |db| {
                db.select_from("wizard")
                    .select(["wizard.year"])
                    .group_by(["wizard.year"])
                    .order_by((aggregate(db.fn_(), name, "wizard.year"), "desc"))
                    .compile()
            },
            expected(&text, params![]),
            expected(&text, params![]),
        );
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_filter_where_in_the_select_clause() {
    for name in FUNCTIONS {
        let (postgres, sqlite) = dialects(&lines(&[
            &format!(r#"select {name}("wizard"."id") filter(where "wizard"."house_id" = @1) as "{name}","#),
            &format!(r#"{name}("wizard"."id") filter(where "wizard"."house_id" = @2) as "another_{name}""#),
            r#"from "wizard""#,
        ]));
        let build = |db: &kiseri::Kiseri| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        aggregate(db.fn_(), name, "wizard.id")
                            .filter_where("wizard.house_id", "=", 1)
                            .as_(name),
                        aggregate(eb.fn_(), name, "wizard.id")
                            .filter_where("wizard.house_id", "=", 1)
                            .as_(&format!("another_{name}")),
                    ]
                })
                .compile()
        };
        test_sql_without_mysql(build, expected(&postgres, params![1, 1]), expected(&sqlite, params![1, 1]));
        test_sql_mysql_error(build, refused(Clause::FilterWhere));
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_filter_where_and_in_the_select_clause() {
    for name in FUNCTIONS {
        let (postgres, sqlite) = dialects(&lines(&[
            &format!(
                r#"select {name}("wizard"."id") filter(where "wizard"."house_id" = @1 and "wizard"."year" is not null) as "{name}","#
            ),
            &format!(
                r#"{name}("wizard"."id") filter(where "wizard"."house_id" = @2 and "wizard"."year" is not null) as "another_{name}""#
            ),
            r#"from "wizard""#,
        ]));
        let build = |db: &kiseri::Kiseri| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        aggregate(db.fn_(), name, "wizard.id")
                            .filter_where("wizard.house_id", "=", 1)
                            .filter_where("wizard.year", "is not", None::<i32>)
                            .as_(name),
                        aggregate(eb.fn_(), name, "wizard.id")
                            .filter_where("wizard.house_id", "=", 1)
                            .filter_where("wizard.year", "is not", None::<i32>)
                            .as_(&format!("another_{name}")),
                    ]
                })
                .compile()
        };
        test_sql_without_mysql(build, expected(&postgres, params![1, 1]), expected(&sqlite, params![1, 1]));
        test_sql_mysql_error(build, refused(Clause::FilterWhere));
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_filter_where_or_in_the_select_clause() {
    for name in FUNCTIONS {
        let (postgres, sqlite) = dialects(&lines(&[
            &format!(
                r#"select {name}("wizard"."id") filter(where ("wizard"."house_id" = @1 or "wizard"."year" is not null)) as "{name}","#
            ),
            &format!(
                r#"{name}("wizard"."id") filter(where ("wizard"."house_id" = @2 or "wizard"."year" is not null)) as "another_{name}""#
            ),
            r#"from "wizard""#,
        ]));
        let build = |db: &kiseri::Kiseri| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        aggregate(db.fn_(), name, "wizard.id")
                            .filter_where_expr(|eb| {
                                eb.or([
                                    eb.cmp("wizard.house_id", "=", 1),
                                    eb.cmp("wizard.year", "is not", None::<i32>),
                                ])
                            })
                            .as_(name),
                        aggregate(eb.fn_(), name, "wizard.id")
                            .filter_where_expr(|eb| {
                                eb.or([
                                    eb.cmp("wizard.house_id", "=", 1),
                                    eb.cmp("wizard.year", "is not", None::<i32>),
                                ])
                            })
                            .as_(&format!("another_{name}")),
                    ]
                })
                .compile()
        };
        test_sql_without_mysql(build, expected(&postgres, params![1, 1]), expected(&sqlite, params![1, 1]));
        test_sql_mysql_error(build, refused(Clause::FilterWhere));
    }
}

#[test]
fn should_execute_a_query_with_the_function_of_a_column_filter_where_over_in_the_select_clause() {
    for name in FUNCTIONS {
        let (postgres, sqlite) = dialects(&lines(&[
            &format!(r#"select {name}("wizard"."id") filter(where "wizard"."house_id" = @1) over() as "{name}","#),
            &format!(r#"{name}("wizard"."id") filter(where "wizard"."house_id" = @2) over() as "another_{name}""#),
            r#"from "wizard""#,
        ]));
        let build = |db: &kiseri::Kiseri| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        aggregate(db.fn_(), name, "wizard.id")
                            .filter_where("wizard.house_id", "=", 1)
                            .over(|over| over)
                            .as_(name),
                        aggregate(eb.fn_(), name, "wizard.id")
                            .filter_where("wizard.house_id", "=", 1)
                            .over(|over| over)
                            .as_(&format!("another_{name}")),
                    ]
                })
                .compile()
        };
        test_sql_without_mysql(build, expected(&postgres, params![1, 1]), expected(&sqlite, params![1, 1]));
        test_sql_mysql_error(build, refused(Clause::FilterWhere));
    }
}

#[test]
fn should_execute_a_query_with_count_all_in_the_select_clause() {
    let text = r#"select count(*) as "count", count(*) as "another_count" from "wizard""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        db.fn_().count_all().as_("count"),
                        eb.fn_().count_all().as_("another_count"),
                    ]
                })
                .compile()
        },
        expected(text, params![]),
        expected(text, params![]),
    );
}

#[test]
fn should_execute_a_query_with_count_of_a_table_wildcard_in_the_select_clause() {
    let text = lines(&[
        r#"select count("wizard".*) as "count", count("wizard".*) as "another_count" from "wizard""#,
        r#"inner join "spell" on "spell"."wizard_id" = "wizard"."id""#,
    ]);
    test_sql_postgres(
        |db| {
            db.select_from("wizard")
                .inner_join("spell", "spell.wizard_id", "wizard.id")
                .select_expr(|eb| {
                    [
                        db.fn_().count_all_from("wizard").as_("count"),
                        eb.fn_().count_all_from("wizard").as_("another_count"),
                    ]
                })
                .compile()
        },
        expected(&text, params![]),
    );
}

#[test]
fn sqlite_has_no_table_wildcard_argument() {
    common::test_sql_sqlite_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.fn_().count_all_from("wizard").as_("count")])
                .compile()
        },
        |error| matches!(error, Error::UnsupportedClause { dialect: "SQLite", .. }),
    );
}

#[test]
fn should_execute_a_query_with_count_all_over_in_the_select_clause() {
    let text = r#"select count(*) over() as "count", count(*) over() as "another_count" from "wizard""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        db.fn_().count_all().over(|over| over).as_("count"),
                        eb.fn_().count_all().over(|over| over).as_("another_count"),
                    ]
                })
                .compile()
        },
        expected(text, params![]),
        expected(text, params![]),
    );
}

#[test]
fn should_execute_a_query_with_count_all_filter_where_in_the_select_clause() {
    let (postgres, sqlite) = dialects(&lines(&[
        r#"select count(*) filter(where "house_id" = @1) as "count","#,
        r#"count(*) filter(where "house_id" = @2) as "another_count" from "wizard""#,
    ]));
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select_expr(|eb| {
                [
                    db.fn_().count_all().filter_where("house_id", "=", 1).as_("count"),
                    eb.fn_()
                        .count_all()
                        .filter_where("house_id", "=", 1)
                        .as_("another_count"),
                ]
            })
            .compile()
    };
    test_sql_without_mysql(build, expected(&postgres, params![1, 1]), expected(&sqlite, params![1, 1]));
    test_sql_mysql_error(build, refused(Clause::FilterWhere));
}

#[test]
fn should_execute_dynamic_aggregate_functions() {
    let postgres = lines(&[
        r#"select rank() over() as "rank", rank() over() as "another_rank","#,
        r#"string_agg(distinct "first_name", ',') as "first_names" from "wizard""#,
    ]);
    test_sql_postgres(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        db.fn_().agg("rank", ()).over(|over| over).as_("rank"),
                        eb.fn_().agg("rank", ()).over(|over| over).as_("another_rank"),
                        eb.fn_()
                            .agg("string_agg", ("first_name", sql::raw("','")))
                            .distinct()
                            .as_("first_names"),
                    ]
                })
                .compile()
        },
        expected(&postgres, params![]),
    );
    let sqlite = lines(&[
        r#"select rank() over() as "rank", rank() over() as "another_rank","#,
        r#"group_concat(distinct "first_name") as "first_names" from "wizard""#,
    ]);
    common::test_sql_sqlite(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        db.fn_().agg("rank", ()).over(|over| over).as_("rank"),
                        eb.fn_().agg("rank", ()).over(|over| over).as_("another_rank"),
                        eb.fn_()
                            .agg("group_concat", ["first_name"])
                            .distinct()
                            .as_("first_names"),
                    ]
                })
                .compile()
        },
        expected(&sqlite, params![]),
    );
}

#[test]
fn should_execute_an_order_sensitive_aggregate_function() {
    let text = r#"select string_agg("first_name", ',' order by "first_name" desc) as "first_names" from "wizard""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [eb.fn_()
                        .agg("string_agg", ("first_name", sql::raw("','")))
                        .order_by(("first_name", "desc"))
                        .as_("first_names")]
                })
                .compile()
        },
        expected(text, params![]),
        expected(text, params![]),
    );
}

#[test]
fn should_execute_a_query_with_within_group_order_by_in_the_select_clause() {
    let text =
        r#"select percentile_cont(0.5) within group (order by "artifact"."weight") as "median_weight" from "artifact""#;
    test_sql_postgres(
        |db| {
            db.select_from("artifact")
                .select_expr(|eb| {
                    [eb.fn_()
                        .agg("percentile_cont", [sql::raw("0.5")])
                        .within_group_order_by("artifact.weight")
                        .as_("median_weight")]
                })
                .compile()
        },
        expected(text, params![]),
    );
    common::test_sql_sqlite_error(
        |db| {
            db.select_from("artifact")
                .select_expr(|eb| {
                    [eb.fn_()
                        .agg("percentile_cont", [sql::raw("0.5")])
                        .within_group_order_by("artifact.weight")
                        .as_("median_weight")]
                })
                .compile()
        },
        |error| matches!(error, Error::UnsupportedClause { dialect: "SQLite", .. }),
    );
}

#[test]
fn modifiers_keep_their_order_in_the_call() {
    let (postgres, sqlite) = dialects(
        r#"select string_agg(distinct "first_name", ',' order by "first_name" desc, "last_name") filter(where "year" > @1) over(partition by "house_id" order by "id") as "names" from "wizard""#,
    );
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select_expr(|eb| {
                [eb.fn_()
                    .agg("string_agg", ("first_name", sql::raw("','")))
                    .over(|over| over.partition_by("house_id").order_by("id"))
                    .filter_where("year", ">", 3)
                    .order_by(("first_name", "desc"))
                    .order_by("last_name")
                    .distinct()
                    .as_("names")]
            })
            .compile()
    };
    test_sql_without_mysql(build, expected(&postgres, params![3]), expected(&sqlite, params![3]));
    test_sql_mysql_error(build, refused(Clause::FilterWhere));
}

#[test]
fn filter_where_ref_compares_two_columns() {
    let text = r#"select count("id") filter(where "first_name" = "last_name") as "twins" from "wizard""#;
    let build = |db: &kiseri::Kiseri| {
        db.select_from("wizard")
            .select_expr(|eb| {
                [eb.fn_()
                    .count("id")
                    .filter_where_ref("first_name", "=", "last_name")
                    .as_("twins")]
            })
            .compile()
    };
    test_sql_without_mysql(build, expected(text, params![]), expected(text, params![]));
    test_sql_mysql_error(build, refused(Clause::FilterWhere));
}

#[test]
fn a_function_name_is_checked_before_it_is_written() {
    let hostile = [
        "",
        " ",
        "upper(",
        "upper ()",
        "1upper",
        "a.b.c",
        ".upper",
        "pg.",
        "x; drop table wizard",
        "x) from wizard; --",
        "\"upper\"",
        "up per",
        "upper\n",
        "ünïcode",
        "count(*) --",
    ];
    for name in hostile {
        test_error(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| [eb.fn_().call(name, ["first_name"]).as_("shout")])
                    .compile()
            },
            |error| matches!(error, Error::InvalidFunctionName { name: bad } if bad == name),
        );
        test_error(
            |db| {
                db.select_from("wizard")
                    .select_expr(|eb| [eb.fn_().agg(name, ["first_name"]).as_("shout")])
                    .compile()
            },
            |error| matches!(error, Error::InvalidFunctionName { name: bad } if bad == name),
        );
    }
}

#[test]
fn a_function_name_may_have_a_schema_and_an_underscore() {
    let text = r#"select pg_catalog.upper("first_name") as "a", _hidden("first_name") as "b", Count1("id") as "c" from "wizard""#;
    test_sql(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| {
                    [
                        eb.fn_().call("pg_catalog.upper", ["first_name"]).as_("a"),
                        eb.fn_().call("_hidden", ["first_name"]).as_("b"),
                        eb.fn_().agg("Count1", ["id"]).as_("c"),
                    ]
                })
                .compile()
        },
        expected(text, params![]),
        expected(text, params![]),
    );
}

#[test]
fn a_bad_argument_is_returned_by_compile() {
    test_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.fn_().count("a.b.c.d").as_("n")])
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { .. }),
    );
    test_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.fn_().count("id").order_by(("id", "sideways")).as_("n")])
                .compile()
        },
        |error| matches!(error, Error::InvalidOrderDirection { .. }),
    );
    test_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.fn_().count("id").filter_where("year", "lke", 1).as_("n")])
                .compile()
        },
        |error| matches!(error, Error::InvalidOperator { .. }),
    );
    test_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.fn_().count("id").over(|over| over.partition_by("a..b")).as_("n")])
                .compile()
        },
        |error| matches!(error, Error::InvalidReference { .. }),
    );
    test_error(
        |db| {
            db.select_from("wizard")
                .select_expr(|eb| [eb.fn_().count("id").as_("")])
                .compile()
        },
        |error| matches!(error, Error::InvalidAlias { .. }),
    );
}
