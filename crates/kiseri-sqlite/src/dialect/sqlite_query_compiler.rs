//! Mirrors Kysely's `sqlite-query-compiler.ts`.

use kiseri::Result;
use kiseri::query_compiler::{Clause, DefaultQueryCompiler};

/// Compiles to SQLite SQL: `?` placeholders and `"` identifiers. It refuses what SQLite has no
/// syntax for: lateral joins, `between symmetric`, `using` in a `delete`, `within group`, a
/// table wildcard as a function argument (`count("wizard".*)`), `intersect all`, `except all`,
/// a parenthesized operand of a set operation, `on conflict on constraint`, `distinct on`, and the
/// row locks (`for update`, `skip locked`, ...), more than one table in an `update` or a `delete`,
/// and a `format` on `explain`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct SqliteQueryCompiler;

impl DefaultQueryCompiler for SqliteQueryCompiler {
    fn get_current_parameter_placeholder(&self, _parameter_number: usize) -> String {
        "?".to_owned()
    }

    fn sanitize_identifier(&self, identifier: &str) -> String {
        identifier.replace('"', "\"\"")
    }

    fn get_auto_increment(&self) -> &'static str {
        "autoincrement"
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::LateralJoin
            | Clause::BetweenSymmetric
            | Clause::DeleteUsing
            | Clause::WithinGroup
            | Clause::TableWildcardArgument
            | Clause::IntersectAll
            | Clause::ExceptAll
            | Clause::ParenthesizedSetOperand
            | Clause::OnConstraint
            | Clause::DistinctOn
            | Clause::MergeInto
            | Clause::RowLock
            | Clause::InsertIgnore
            | Clause::OnDuplicateKeyUpdate
            | Clause::UpdateOrderByLimit
            | Clause::DeleteOrderByLimit
            | Clause::ModifyColumn
            | Clause::AddIndex
            | Clause::Unsigned
            | Clause::MultiTableUpdate
            | Clause::MultiTableDelete
            | Clause::ExplainFormat => Err(clause.unsupported_by("SQLite")),
            _ => Ok(()),
        }
    }

    // SQLite writes its explain options bare, as in `explain query plan select ..`, and has no
    // `format`.
    fn get_left_explain_options_wrapper(&self) -> &'static str {
        ""
    }

    fn get_right_explain_options_wrapper(&self) -> &'static str {
        ""
    }

    // SQLite has no `default` keyword in an insert row.
    fn visit_default_insert_value(&self, sql: &mut String) {
        sql.push_str("null");
    }
}
