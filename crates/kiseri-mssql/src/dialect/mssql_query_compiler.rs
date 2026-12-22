//! The SQL Server compiler: T-SQL's quoting and placeholders, the core hooks that turn `limit`,
//! `offset`, and `returning` into offset and fetch and `output`, and the T-SQL refusals.

use std::fmt::Write as _;

use kiseri::query_compiler::{Clause, DefaultQueryCompiler};
use kiseri::{Error, Result, Value};

/// Compiles to T-SQL: `[name]` identifiers (a `]` doubles), `@P1, @P2, ...` placeholders, `1` and
/// `0` for booleans, `N'text'` literals, and `identity` for an auto-incrementing column.
///
/// - `limit` and `offset` write `offset <n> rows fetch next <n> rows only`, and a query with no
///   `order by` gets `order by (select null)`, because `offset` is valid only after an `order by`.
///   A set operation or a `select distinct` gets `order by 1`, since the server rejects
///   `(select null)` there.
/// - `returning` writes `output inserted.<column>` (`deleted.` in a `delete`) where T-SQL puts it,
///   before `values`, `from`, and `where`. A table with an enabled trigger rejects it.
/// - A recursive `with` drops the `recursive` keyword, a `delete .. using` writes a second `from`,
///   a `merge` ends with `;`, and `alter table` writes `add` once and `alter column` with no `type`.
/// - A portable column type maps to its T-SQL type: `boolean` to `bit`, `uuid` to
///   `uniqueidentifier`, `text` and `json` to `nvarchar(max)`, `timestamp` to `datetime2`, and
///   `timestamptz` to `datetimeoffset`, a size included.
///
/// It refuses what T-SQL has no syntax for: `on conflict`, `insert ignore`, `on duplicate key
/// update`, `replace into`, `insert or <action>`, row locks, `materialized` on a common table
/// expression, a lateral join, `filter (where ..)`, `between symmetric`, `intersect all`, `except
/// all`, `distinct on`, `deferrable`, `unsigned`, `generated .. as identity`, a `stored` generated
/// column, a JSON path or operator chain, `explain` with a format, `order by` and `limit` on an
/// `update` or a `delete`, more than one table in an `update` or a `delete`, `modify column`,
/// `add index`, and `create table` or `create index` with `if not exists`.
///
/// Since v0.7.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct MssqlQueryCompiler;

/// The T-SQL spelling of a portable type name, size included; any other name stays.
fn t_sql_type(data_type: &str) -> String {
    match data_type {
        "boolean" => "bit".to_owned(),
        "uuid" => "uniqueidentifier".to_owned(),
        "text" | "json" => "nvarchar(max)".to_owned(),
        "timestamp" => "datetime2".to_owned(),
        "timestamptz" => "datetimeoffset".to_owned(),
        other => {
            if let Some(size) = other.strip_prefix("timestamptz(") {
                format!("datetimeoffset({size}")
            } else if let Some(size) = other.strip_prefix("timestamp(") {
                format!("datetime2({size}")
            } else {
                other.to_owned()
            }
        }
    }
}

impl DefaultQueryCompiler for MssqlQueryCompiler {
    fn get_left_identifier_wrapper(&self) -> &'static str {
        "["
    }

    fn get_right_identifier_wrapper(&self) -> &'static str {
        "]"
    }

    /// T-SQL escapes only the closing bracket: `[a[b]` is valid, and `]` is written `]]`.
    fn sanitize_identifier(&self, identifier: &str) -> String {
        identifier.replace(']', "]]")
    }

    /// The names are `@P1`, `@P2`, and so on, which the driver's protocol gives its parameters.
    fn get_current_parameter_placeholder(&self, parameter_number: usize) -> String {
        format!("@P{parameter_number}")
    }

    /// A Unicode literal: a plain `'text'` is read in the database's code page, which loses
    /// characters.
    fn append_string_literal(&self, sql: &mut String, value: &str) {
        sql.push_str("N'");
        sql.push_str(&self.sanitize_string_literal(value));
        sql.push('\'');
    }

    fn get_auto_increment(&self) -> &'static str {
        "identity"
    }

    /// T-SQL has no `true` and `false`: a boolean is `1` or `0`. Bytes, non-finite floats, and the
    /// JSON, UUID, and date variants have no literal form.
    fn append_immediate_value(&self, sql: &mut String, value: &Value) -> Result<()> {
        match value {
            Value::Null => sql.push_str("null"),
            Value::Bool(v) => sql.push(if *v { '1' } else { '0' }),
            Value::I64(v) => {
                let _ = write!(sql, "{v}");
            }
            Value::F64(v) if v.is_finite() => {
                let _ = write!(sql, "{v}");
            }
            Value::Text(v) => self.append_string_literal(sql, v),
            _ => {
                return Err(Error::InvalidImmediateValue {
                    value: format!("{value:?}"),
                });
            }
        }
        Ok(())
    }

    /// `cast(.. as text)` is error 529 in T-SQL, and `cast(.. as timestamp)` is a `rowversion`.
    fn get_cast_data_type(&self, data_type: &str) -> String {
        t_sql_type(data_type)
    }

    fn get_column_data_type(&self, data_type: &str) -> String {
        t_sql_type(data_type)
    }

    fn paginate_with_offset_fetch(&self) -> bool {
        true
    }

    fn returning_as_output(&self) -> bool {
        true
    }

    fn recursive_keyword(&self) -> bool {
        false
    }

    fn get_delete_using_keyword(&self) -> &'static str {
        "from"
    }

    fn get_merge_terminator(&self) -> &'static str {
        ";"
    }

    fn get_add_column_keyword(&self) -> &'static str {
        "add "
    }

    fn add_columns_share_keyword(&self) -> bool {
        true
    }

    fn get_alter_column_type_keyword(&self) -> &'static str {
        ""
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::OnConflict
            | Clause::OnConstraint
            | Clause::InsertIgnore
            | Clause::OnDuplicateKeyUpdate
            | Clause::ReplaceInto
            | Clause::InsertOrAction
            | Clause::InsertOrAbortFailRollback
            | Clause::RowLock
            | Clause::ForShare
            | Clause::KeyRowLock
            | Clause::MaterializedCte
            | Clause::LateralJoin
            | Clause::FilterWhere
            | Clause::BetweenSymmetric
            | Clause::IntersectAll
            | Clause::ExceptAll
            | Clause::DistinctOn
            | Clause::Deferrable
            | Clause::Unsigned
            | Clause::Identity
            | Clause::StoredGeneratedColumn
            | Clause::JsonPath
            | Clause::JsonOperatorChain
            | Clause::ExplainFormat
            | Clause::UpdateOrderByLimit
            | Clause::DeleteOrderByLimit
            | Clause::MultiTableUpdate
            | Clause::MultiTableDelete
            | Clause::ModifyColumn
            | Clause::AddIndex
            | Clause::CreateTableIfNotExists
            | Clause::CreateIndexIfNotExists => Err(clause.unsupported_by("SQL Server")),
            _ => Ok(()),
        }
    }
}
