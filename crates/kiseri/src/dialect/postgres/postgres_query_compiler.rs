//! Mirrors Kysely's `dialect/postgres/postgres-query-compiler.ts`.

use crate::query_compiler::DefaultQueryCompiler;

/// Compiles to Postgres SQL: `$1, $2, ...` placeholders and `"` identifiers.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct PostgresQueryCompiler;

impl DefaultQueryCompiler for PostgresQueryCompiler {
    fn sanitize_identifier(&self, identifier: &str) -> String {
        identifier.replace('"', "\"\"")
    }
}
