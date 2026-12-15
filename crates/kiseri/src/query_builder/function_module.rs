//! Mirrors Kysely's `query-builder/function-module.ts`.

use super::{AggregateFunctionBuilder, QueryContext};
use crate::Expression;
use crate::operation_node::{ExpressionNode, FunctionNode, SelectAllNode};
use crate::parser::reference_parser::{IntoArguments, IntoReference};
use crate::parser::select_parser::parse_table_wildcard;

/// Builds function calls, from [`ExpressionBuilder::fn_`](crate::ExpressionBuilder::fn_).
///
/// Kysely's `eb.fn(name, args)` is [`call`](Self::call) here, because `fn` is a keyword.
/// Arguments are references, as in Kysely: a string is a column, so a value goes through
/// `eb.val(..)` and a literal through `eb.lit(..)`. Arguments of different kinds go in a tuple,
/// `(eb.ref_("first_name"), eb.val(""))`; one kind goes in an array.
///
/// A function name is written into the SQL as it is, unquoted, so `call` and `agg` accept only
/// `name` or `schema.name` made of letters, digits, and underscores; `compile()` fails for any
/// other name.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
/// let query = db
///     .select_from("wizard")
///     .select_expr(|eb| {
///         [
///             eb.fn_().count_all().as_("wizards"),
///             eb.fn_().max("year").as_("last_year"),
///             eb.fn_().coalesce(("middle_name", eb.val("none"))).as_("middle_name"),
///             eb.fn_().call("upper", ["last_name"]).as_("shout"),
///         ]
///     })
///     .compile()?;
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"select count(*) as "wizards", max("year") as "last_year", "#,
///         r#"coalesce("middle_name", $1) as "middle_name", upper("last_name") as "shout" from "wizard""#
///     )
/// );
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct FunctionModule {
    context: QueryContext,
}

impl FunctionModule {
    pub(crate) fn new(context: QueryContext) -> Self {
        Self { context }
    }

    /// A function call, `name(args)`. `args` is an array, a `Vec`, a tuple, or `()` for none.
    ///
    /// Since v0.1.0.
    pub fn call(&self, name: &str, args: impl IntoArguments) -> Expression {
        Expression::from_result(args.into_arguments().map(|arguments| {
            ExpressionNode::Function(FunctionNode {
                func: name.to_owned(),
                arguments,
            })
        }))
    }

    /// An aggregate function call that takes modifiers (`distinct`, `filter_where`, `over`, ..),
    /// `name(args)`. `args` is as in [`call`](Self::call).
    ///
    /// Since v0.1.0.
    pub fn agg(&self, name: &str, args: impl IntoArguments) -> AggregateFunctionBuilder {
        AggregateFunctionBuilder::new(self.context.clone(), name, args.into_arguments())
    }

    /// `avg(expr)`.
    ///
    /// Since v0.1.0.
    pub fn avg(&self, expr: impl IntoReference) -> AggregateFunctionBuilder {
        self.agg("avg", [expr])
    }

    /// `count(expr)`.
    ///
    /// Since v0.1.0.
    pub fn count(&self, expr: impl IntoReference) -> AggregateFunctionBuilder {
        self.agg("count", [expr])
    }

    /// `max(expr)`.
    ///
    /// Since v0.1.0.
    pub fn max(&self, expr: impl IntoReference) -> AggregateFunctionBuilder {
        self.agg("max", [expr])
    }

    /// `min(expr)`.
    ///
    /// Since v0.1.0.
    pub fn min(&self, expr: impl IntoReference) -> AggregateFunctionBuilder {
        self.agg("min", [expr])
    }

    /// `sum(expr)`.
    ///
    /// Since v0.1.0.
    pub fn sum(&self, expr: impl IntoReference) -> AggregateFunctionBuilder {
        self.agg("sum", [expr])
    }

    /// `count(*)`.
    ///
    /// Since v0.1.0.
    pub fn count_all(&self) -> AggregateFunctionBuilder {
        AggregateFunctionBuilder::new(
            self.context.clone(),
            "count",
            Ok(vec![ExpressionNode::SelectAll(SelectAllNode)]),
        )
    }

    /// `count("table".*)`, the table as `table` or `schema.table`. SQLite has no table wildcard
    /// argument, so `compile()` fails there with [`Error::UnsupportedClause`](crate::Error).
    ///
    /// Since v0.1.0.
    pub fn count_all_from(&self, table: &str) -> AggregateFunctionBuilder {
        let aggregated = parse_table_wildcard(table).map(|reference| vec![ExpressionNode::Reference(reference)]);
        AggregateFunctionBuilder::new(self.context.clone(), "count", aggregated)
    }

    /// `coalesce(args)`, the first argument that is not null. `args` is as in
    /// [`call`](Self::call).
    ///
    /// Since v0.1.0.
    pub fn coalesce(&self, args: impl IntoArguments) -> Expression {
        self.call("coalesce", args)
    }
}
