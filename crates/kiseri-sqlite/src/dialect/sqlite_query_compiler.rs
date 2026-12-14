//! Mirrors Kysely's `dialect/sqlite/sqlite-query-compiler.ts`.

use kiseri::query_compiler::DefaultQueryCompiler;

/// Compiles to SQLite SQL: `?` placeholders and `"` identifiers.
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

    // SQLite has no `default` keyword in an insert row.
    fn visit_default_insert_value(&self, sql: &mut String) {
        sql.push_str("null");
    }
}
