//! The ClickHouse compiler: typed placeholders, backslash escaping, and the ClickHouse forms and
//! refusals.

use kiseri::query_compiler::{Clause, DefaultQueryCompiler};
use kiseri::{Result, Value};

/// Compiles to ClickHouse SQL. A placeholder names the type of its value (`{p1:Int64}`), and the
/// value travels beside the SQL. Identifiers take `"`, and a backslash is escaped in identifiers
/// and in text written into the SQL, because ClickHouse reads it as an escape in both.
///
/// It writes ClickHouse's form where that differs:
///
/// - an `update` is `alter table .. update`, and an `update` or a `delete` with no condition ends
///   with `where true`; both name the columns of their table without it (`"id"` for `wizard.id`);
/// - `union`, `intersect`, and `except` write `distinct`, and a set operation with an `order by`,
///   a `limit`, or an `offset` is wrapped in `select * from (..)`;
/// - `rename_to` is `rename table`;
/// - the options of an `explain` have no parentheses;
/// - the column types `uuid`, `json`, and `timestamp` are `UUID`, `JSON`, and `DateTime64(6)`, in
///   a `cast` too. ClickHouse's own `timestamp` keeps whole seconds only.
///
/// It refuses what ClickHouse cannot run with
/// [`Error::UnsupportedClause`](kiseri::Error::UnsupportedClause) when the query compiles:
/// `returning`, `on conflict` and the other upsert forms, `merge`, row locks, lateral joins, more
/// than one table, `from`, `using`, `order by`, and `limit` in an `update` or a `delete`, `between
/// symmetric`, `within group`, a table wildcard as a function argument, JSON paths and operators,
/// an `explain` format, `unique`, foreign keys, a named primary key, `deferrable`, a partial
/// index, `add index`, auto-increment, identity, and `stored` columns, and temporary tables.
///
/// Since v0.9.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClickhouseQueryCompiler;

fn type_name(data_type: &str) -> String {
    match data_type {
        "uuid" => "UUID",
        "json" => "JSON",
        "timestamp" => "DateTime64(6)",
        name => name,
    }
    .to_owned()
}

/// The ClickHouse type a value that is not null is sent as.
pub(crate) fn parameter_type(value: &Value) -> &'static str {
    match value {
        Value::Bool(_) => "Bool",
        Value::I64(_) => "Int64",
        Value::F64(_) => "Float64",
        #[cfg(feature = "jiff")]
        Value::Date(_) => "Date32",
        // A `String` with a fraction does not convert to a `DateTime` column on 26.3.
        #[cfg(feature = "jiff")]
        Value::DateTime(_) | Value::Timestamp(_) => "DateTime64(6, 'UTC')",
        // Text, and what ClickHouse converts from text: bytes, JSON, UUID, and a time of day.
        _ => "String",
    }
}

impl DefaultQueryCompiler for ClickhouseQueryCompiler {
    fn get_typed_parameter_placeholder(&self, parameter_number: usize, value: &Value) -> String {
        match value {
            // `Nullable(Nothing)` is refused by 26.3 and 26.8; a null of this type goes into a
            // column of any type.
            Value::Null => format!("{{p{parameter_number}:Nullable(String)}}"),
            value => format!("{{p{parameter_number}:{}}}", parameter_type(value)),
        }
    }

    fn sanitize_identifier(&self, identifier: &str) -> String {
        identifier.replace('\\', "\\\\").replace('"', "\"\"")
    }

    fn sanitize_string_literal(&self, value: &str) -> String {
        value.replace('\\', "\\\\").replace('\'', "''")
    }

    fn get_cast_data_type(&self, data_type: &str) -> String {
        type_name(data_type)
    }

    fn get_column_data_type(&self, data_type: &str) -> String {
        type_name(data_type)
    }

    fn set_operations_write_distinct(&self) -> bool {
        true
    }

    fn wrap_ordered_set_operations(&self) -> bool {
        true
    }

    fn update_as_alter_table(&self) -> bool {
        true
    }

    fn write_where_true(&self) -> bool {
        true
    }

    fn rename_table_statement(&self) -> bool {
        true
    }

    // ClickHouse writes the options bare: `explain plan indexes = 1 select ..`.
    fn get_left_explain_options_wrapper(&self) -> &'static str {
        ""
    }

    fn get_right_explain_options_wrapper(&self) -> &'static str {
        ""
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::InsertReturning
            | Clause::UpdateReturning
            | Clause::DeleteReturning
            | Clause::OnConflict
            | Clause::OnConstraint
            | Clause::OnDuplicateKeyUpdate
            | Clause::InsertIgnore
            | Clause::InsertOrAction
            | Clause::InsertOrAbortFailRollback
            | Clause::ReplaceInto
            | Clause::MergeInto
            | Clause::RowLock
            | Clause::KeyRowLock
            | Clause::ForShare
            | Clause::LateralJoin
            | Clause::MultiTableUpdate
            | Clause::MultiTableDelete
            | Clause::UpdateFrom
            | Clause::DeleteUsing
            | Clause::UpdateOrderByLimit
            | Clause::DeleteOrderByLimit
            | Clause::BetweenSymmetric
            | Clause::WithinGroup
            | Clause::TableWildcardArgument
            | Clause::JsonPath
            | Clause::JsonOperatorChain
            | Clause::ExplainFormat
            | Clause::Unique
            | Clause::ForeignKey
            | Clause::ForeignKeyAction
            | Clause::NamedPrimaryKey
            | Clause::Deferrable
            | Clause::PartialIndex
            | Clause::AddIndex
            | Clause::AutoIncrement
            | Clause::Identity
            | Clause::StoredGeneratedColumn
            | Clause::TemporaryTable => Err(clause.unsupported_by("ClickHouse")),
            _ => Ok(()),
        }
    }
}
