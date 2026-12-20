//! Mirrors Kysely's `postgres-query-compiler.ts`.

use kiseri::Result;
use kiseri::query_compiler::{Clause, DefaultQueryCompiler};

/// Compiles to Postgres SQL: `$1, $2, ...` placeholders and `"` identifiers. A text value written
/// into the SQL (a column default, a partial-index condition) is an `E'...'` string with `\` and
/// `'` doubled, which reads the same whatever `standard_conforming_strings` is set to. It refuses
/// SQLite's `insert or <action>` and `replace into`, and a JSON path string (`->$`, `->>$`), which
/// Postgres has no syntax for.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct PostgresQueryCompiler;

impl DefaultQueryCompiler for PostgresQueryCompiler {
    fn sanitize_identifier(&self, identifier: &str) -> String {
        identifier.replace('"', "\"\"")
    }

    fn sanitize_string_literal(&self, value: &str) -> String {
        value.replace('\\', "\\\\").replace('\'', "''")
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::InsertOrAction
            | Clause::ReplaceInto
            | Clause::JsonPath
            | Clause::InsertIgnore
            | Clause::OnDuplicateKeyUpdate
            | Clause::UpdateOrderByLimit
            | Clause::DeleteOrderByLimit
            | Clause::ModifyColumn
            | Clause::AddIndex
            | Clause::Unsigned
            | Clause::MultiTableUpdate
            | Clause::MultiTableDelete => Err(clause.unsupported_by("Postgres")),
            _ => Ok(()),
        }
    }

    fn append_string_literal(&self, sql: &mut String, value: &str) {
        sql.push_str("E'");
        sql.push_str(&self.sanitize_string_literal(value));
        sql.push('\'');
    }
}
