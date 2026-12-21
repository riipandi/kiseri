//! The DuckDB compiler: the default text, the DuckDB refusals, and parenthesized JSON references.

use kiseri::Result;
use kiseri::query_compiler::{Clause, DefaultQueryCompiler};

/// Compiles to DuckDB SQL: `$1, $2, ...` placeholders and `"` identifiers, which DuckDB reads as
/// the default compiler writes them. It writes a JSON reference in parentheses, because DuckDB
/// binds `->` looser than `=`, and it refuses what DuckDB has no syntax for: row locks, `between
/// symmetric`, `on conflict on constraint`, `replace into`, `insert ignore`, `on duplicate key
/// update`, `insert or abort`, `or fail`, and `or rollback`, `order by` and `limit` on an
/// `update` or a `delete`, more than one table in an `update` or a `delete`, `modify column`,
/// `add index`, `unsigned`, `deferrable`, a partial index, auto-increment, identity, and `stored`
/// columns, and a foreign-key action that is not `restrict` or `no action`.
///
/// Since v0.6.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct DuckdbQueryCompiler;

impl DefaultQueryCompiler for DuckdbQueryCompiler {
    fn parenthesize_json_reference(&self) -> bool {
        true
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::RowLock
            | Clause::KeyRowLock
            | Clause::ForShare
            | Clause::BetweenSymmetric
            | Clause::OnConstraint
            | Clause::ReplaceInto
            | Clause::InsertIgnore
            | Clause::OnDuplicateKeyUpdate
            | Clause::InsertOrAbortFailRollback
            | Clause::UpdateOrderByLimit
            | Clause::DeleteOrderByLimit
            | Clause::MultiTableUpdate
            | Clause::MultiTableDelete
            | Clause::ModifyColumn
            | Clause::AddIndex
            | Clause::Unsigned
            | Clause::Deferrable
            | Clause::PartialIndex
            | Clause::AutoIncrement
            | Clause::Identity
            | Clause::StoredGeneratedColumn
            | Clause::ForeignKeyAction => Err(clause.unsupported_by("DuckDB")),
            _ => Ok(()),
        }
    }
}
