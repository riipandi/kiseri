//! Mirrors Kysely's `query-compiler/default-query-compiler.ts`, for the node kinds this crate has.
//!
//! Kysely keeps the SQL being written in fields of the compiler and resets them on each
//! `compileQuery`. Here the hooks live on a stateless trait, and each compile writes into a
//! private `Printer`, so one compiler serves any number of concurrent calls.

use std::fmt::Write as _;
use std::mem;

use super::{CompiledQuery, QueryCompiler};
use crate::error::{Error, Result};
use crate::operation_node::*;
use crate::query_id::QueryId;
use crate::value::Value;

/// A clause some database cannot run. A dialect names the ones its database rejects in
/// [`DefaultQueryCompiler::check_clause`].
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Clause {
    /// `inner join lateral`, `left join lateral`, and `cross join lateral`.
    LateralJoin,
    /// `between symmetric`.
    BetweenSymmetric,
    /// `using` in a `delete`.
    DeleteUsing,
    /// `within group (order by ..)` after an aggregate function.
    WithinGroup,
    /// A table wildcard as a function argument, as in `count("wizard".*)`.
    TableWildcardArgument,
    /// `intersect all`.
    IntersectAll,
    /// `except all`.
    ExceptAll,
    /// A parenthesized query as the operand of a set operation.
    ParenthesizedSetOperand,
    /// `on conflict on constraint "name"`.
    OnConstraint,
    /// `insert or <action> into`.
    InsertOrAction,
    /// `replace into`.
    ReplaceInto,
    /// `select distinct on (..)`.
    DistinctOn,
    /// `for update`, `for share`, `for no key update`, `for key share`, `nowait`, and
    /// `skip locked`.
    RowLock,
    /// `merge into`.
    MergeInto,
    /// A JSON path string after `->` or `->>`, as in `"profile"->>'$."auth"'`.
    JsonPath,
    /// `returning` on an `insert` or `replace`.
    ///
    /// Since v0.3.0.
    InsertReturning,
    /// `returning` on an `update`.
    ///
    /// Since v0.3.0.
    UpdateReturning,
    /// `returning` on a `delete`.
    ///
    /// Since v0.3.0.
    DeleteReturning,
    /// `on conflict`, with or without a target, a constraint, or `do update`.
    ///
    /// Since v0.3.0.
    OnConflict,
    /// `full join`.
    ///
    /// Since v0.3.0.
    FullJoin,
    /// `filter (where ..)` after an aggregate function.
    ///
    /// Since v0.3.0.
    FilterWhere,
    /// `materialized` and `not materialized` on a common table expression.
    ///
    /// Since v0.3.0.
    MaterializedCte,
    /// `insert ignore into`.
    ///
    /// Since v0.3.0.
    InsertIgnore,
    /// `on duplicate key update`.
    ///
    /// Since v0.3.0.
    OnDuplicateKeyUpdate,
    /// `order by` or `limit` on an `update`.
    ///
    /// Since v0.3.0.
    UpdateOrderByLimit,
    /// `order by` or `limit` on a `delete`.
    ///
    /// Since v0.3.0.
    DeleteOrderByLimit,
    /// `modify column` in an `alter table`.
    ///
    /// Since v0.3.0.
    ModifyColumn,
    /// `add index` in an `alter table`.
    ///
    /// Since v0.3.0.
    AddIndex,
    /// `unsigned` after a column's type.
    ///
    /// Since v0.3.0.
    Unsigned,
    /// `from` (and the joins after it) in an `update`.
    ///
    /// Since v0.3.0.
    UpdateFrom,
    /// `deferrable`, `not deferrable`, `initially deferred`, and `initially immediate` on a
    /// constraint.
    ///
    /// Since v0.3.0.
    Deferrable,
    /// `create index if not exists`.
    ///
    /// Since v0.3.0.
    CreateIndexIfNotExists,
    /// `drop index if exists`.
    ///
    /// Since v0.3.0.
    DropIndexIfExists,
    /// `where` on a `create index`, a partial index.
    ///
    /// Since v0.3.0.
    PartialIndex,
    /// A `with` clause before an `insert` or `replace`; the `with` of the `select` an insert reads
    /// is not this clause.
    ///
    /// Since v0.3.0.
    WithBeforeInsert,
    /// `for no key update` and `for key share`, the row locks that name no key.
    ///
    /// Since v0.3.0.
    KeyRowLock,
    /// `offset` with no `limit` before it.
    ///
    /// Since v0.3.0.
    OffsetWithoutLimit,
    /// `for share`, the shared row lock.
    ///
    /// Since v0.4.0.
    ForShare,
    /// A JSON operator chain, `->` between steps and `->>` before the last, as in
    /// `"profile"->'auth'->>'roles'`.
    ///
    /// Since v0.4.0.
    JsonOperatorChain,
    /// More than one table in an `update`, as in `update "a", "b" set ..`.
    ///
    /// Since v0.5.0.
    MultiTableUpdate,
    /// More than one table in the `from` of a `delete`, as in `delete from "a", "b" using ..`.
    ///
    /// Since v0.5.0.
    MultiTableDelete,
    /// A `format` on `explain`.
    ///
    /// Since v0.5.0.
    ExplainFormat,
    /// `insert or abort`, `insert or fail`, and `insert or rollback`; `insert or replace` and
    /// `insert or ignore` are [`Clause::InsertOrAction`] only.
    ///
    /// Since v0.6.0.
    InsertOrAbortFailRollback,
    /// An auto-incrementing column, as in `.auto_increment()`.
    ///
    /// Since v0.6.0.
    AutoIncrement,
    /// `generated .. as identity` on a column.
    ///
    /// Since v0.6.0.
    Identity,
    /// `stored` after a generated column's expression.
    ///
    /// Since v0.6.0.
    StoredGeneratedColumn,
    /// `on delete` or `on update` with `cascade`, `set null`, or `set default` on a foreign key;
    /// `restrict` and `no action` are not this clause.
    ///
    /// Since v0.6.0.
    ForeignKeyAction,
    /// A savepoint: `savepoint`, `rollback_to_savepoint`, and `release_savepoint` on a
    /// transaction. A transaction checks it through the adapter's
    /// [`supports_savepoints`](crate::dialect::DialectAdapter::supports_savepoints), before any SQL.
    ///
    /// Since v0.6.0.
    Savepoint,
    /// An isolation level on a transaction. A transaction checks it through the adapter's
    /// [`supports_isolation_levels`](crate::dialect::DialectAdapter::supports_isolation_levels),
    /// before any SQL.
    ///
    /// Since v0.6.0.
    IsolationLevel,
    /// `create table if not exists`.
    ///
    /// Since v0.7.0.
    CreateTableIfNotExists,
    /// A uniqueness rule: `unique` on a column, a unique constraint, and `unique` on an index, in
    /// `create index` and in an `alter table`.
    ///
    /// Since v0.9.0.
    Unique,
    /// A foreign key: `references` on a column, and a foreign key constraint.
    ///
    /// Since v0.9.0.
    ForeignKey,
    /// A name on a primary key constraint, as in `constraint "wizard_pk" primary key ("id")`; one
    /// without a name is not this clause.
    ///
    /// Since v0.9.0.
    NamedPrimaryKey,
    /// `create temporary table`.
    ///
    /// Since v0.9.0.
    TemporaryTable,
}

impl Clause {
    /// How an [`Error::UnsupportedClause`] names the clause.
    ///
    /// Since v0.1.0.
    pub fn name(self) -> &'static str {
        match self {
            Self::LateralJoin => "a lateral join",
            Self::BetweenSymmetric => "`between symmetric`",
            Self::DeleteUsing => "`using` in a delete",
            Self::WithinGroup => "`within group`",
            Self::TableWildcardArgument => "a table wildcard (`table.*`) as a function argument",
            Self::IntersectAll => "`intersect all`",
            Self::ExceptAll => "`except all`",
            Self::ParenthesizedSetOperand => "a parenthesized query as the operand of a set operation",
            Self::OnConstraint => "`on conflict on constraint`",
            Self::InsertOrAction => "`insert or <action>`",
            Self::ReplaceInto => "`replace into`",
            Self::DistinctOn => "`distinct on`",
            Self::RowLock => "a row lock (`for update`, `for share`, `skip locked`, ...)",
            Self::JsonPath => "a JSON path (`->$` or `->>$`)",
            Self::MergeInto => "`merge into`",
            Self::InsertReturning => "`returning` on an insert",
            Self::UpdateReturning => "`returning` on an update",
            Self::DeleteReturning => "`returning` on a delete",
            Self::OnConflict => "`on conflict`",
            Self::FullJoin => "a full join",
            Self::FilterWhere => "`filter (where ..)` on an aggregate function",
            Self::MaterializedCte => "`materialized` on a common table expression",
            Self::InsertIgnore => "`insert ignore`",
            Self::OnDuplicateKeyUpdate => "`on duplicate key update`",
            Self::UpdateOrderByLimit => "`order by` or `limit` on an update",
            Self::DeleteOrderByLimit => "`order by` or `limit` on a delete",
            Self::ModifyColumn => "`modify column`",
            Self::AddIndex => "`add index` in an `alter table`",
            Self::Unsigned => "`unsigned` on a column",
            Self::UpdateFrom => "`from` in an update",
            Self::Deferrable => "`deferrable` on a constraint",
            Self::CreateIndexIfNotExists => "`create index if not exists`",
            Self::DropIndexIfExists => "`drop index if exists`",
            Self::PartialIndex => "a partial index (`create index .. where ..`)",
            Self::WithBeforeInsert => "`with` before an insert",
            Self::KeyRowLock => "`for no key update` and `for key share`",
            Self::OffsetWithoutLimit => "`offset` without `limit`",
            Self::ForShare => "`for share`",
            Self::JsonOperatorChain => "a JSON operator chain (`->` or `->>`)",
            Self::MultiTableUpdate => "more than one table in an update",
            Self::MultiTableDelete => "more than one table in a delete",
            Self::ExplainFormat => "a `format` on `explain`",
            Self::InsertOrAbortFailRollback => "`insert or abort`, `insert or fail`, and `insert or rollback`",
            Self::AutoIncrement => "an auto-incrementing column",
            Self::Identity => "`generated .. as identity`",
            Self::StoredGeneratedColumn => "a `stored` generated column",
            Self::ForeignKeyAction => "`cascade`, `set null`, and `set default` on a foreign key",
            Self::Savepoint => "a savepoint",
            Self::IsolationLevel => "an isolation level",
            Self::CreateTableIfNotExists => "`create table if not exists`",
            Self::Unique => "`unique`",
            Self::ForeignKey => "a foreign key",
            Self::NamedPrimaryKey => "a name on a primary key constraint",
            Self::TemporaryTable => "a temporary table",
        }
    }

    /// The error for a database that cannot run this clause: `dialect` is the database's name,
    /// as in `Clause::LateralJoin.unsupported_by("SQLite")`.
    ///
    /// Since v0.1.0.
    pub fn unsupported_by(self, dialect: &'static str) -> Error {
        Error::UnsupportedClause {
            clause: self.name(),
            dialect,
        }
    }
}

/// The SQL every dialect shares, with the hooks a dialect overrides.
///
/// Implement this for a unit struct and override a hook, as a Kysely dialect extends
/// `DefaultQueryCompiler`: the type then compiles through [`QueryCompiler`]. With no override the
/// output uses `$1, $2, ...` placeholders and `"` around identifiers.
///
/// Since v0.1.0.
pub trait DefaultQueryCompiler {
    /// The text before an identifier.
    fn get_left_identifier_wrapper(&self) -> &'static str {
        "\""
    }

    /// The text after an identifier.
    fn get_right_identifier_wrapper(&self) -> &'static str {
        "\""
    }

    /// The placeholder for the parameter just added; `parameter_number` counts from 1.
    fn get_current_parameter_placeholder(&self, parameter_number: usize) -> String {
        format!("${parameter_number}")
    }

    /// The placeholder for the parameter just added, for a database whose placeholder names the
    /// type of the value: ClickHouse writes `{p1:Int64}`. `parameter_number` counts from 1. Only
    /// the type of `value` may shape the result, never its content, because the result is written
    /// into the SQL as it is. The default is
    /// [`get_current_parameter_placeholder`](DefaultQueryCompiler::get_current_parameter_placeholder),
    /// which a dialect without typed placeholders overrides instead.
    ///
    /// Since v0.9.0.
    fn get_typed_parameter_placeholder(&self, parameter_number: usize, value: &Value) -> String {
        let _ = value;
        self.get_current_parameter_placeholder(parameter_number)
    }

    /// Escapes an identifier by doubling each wrapper character in it.
    ///
    /// A dialect that overrides the wrappers keeps this contract: the result, between the
    /// wrappers, is one identifier whatever the input holds.
    fn sanitize_identifier(&self, identifier: &str) -> String {
        let left = self.get_left_identifier_wrapper();
        let right = self.get_right_identifier_wrapper();
        let mut sanitized = String::with_capacity(identifier.len());
        let mut buffer = [0; 4];
        for c in identifier.chars() {
            sanitized.push(c);
            let c: &str = c.encode_utf8(&mut buffer);
            if c == left {
                sanitized.push_str(left);
            } else if c == right {
                sanitized.push_str(right);
            }
        }
        sanitized
    }

    /// Escapes text for a single-quoted string literal by doubling each `'`.
    fn sanitize_string_literal(&self, value: &str) -> String {
        value.replace('\'', "''")
    }

    /// Escapes a member name that goes between the double quotes of a JSON path in a string
    /// literal (`'$."name"'`): `'` is doubled, and `"` and `\` get a backslash. Escaping `\` keeps
    /// a member from ending the JSON string, and from turning the `'` that follows it into an
    /// escaped quote in a database that reads `\` in string literals.
    fn sanitize_json_path_member(&self, value: &str) -> String {
        let mut sanitized = String::with_capacity(value.len());
        for c in value.chars() {
            match c {
                '\\' => sanitized.push_str("\\\\"),
                '\'' => sanitized.push_str("''"),
                '"' => sanitized.push_str("\\\""),
                c => sanitized.push(c),
            }
        }
        sanitized
    }

    /// Writes `value` as a quoted string literal, escaped through
    /// [`DefaultQueryCompiler::sanitize_string_literal`].
    fn append_string_literal(&self, sql: &mut String, value: &str) {
        sql.push('\'');
        sql.push_str(&self.sanitize_string_literal(value));
        sql.push('\'');
    }

    /// The keyword that marks an auto-incrementing column in a column definition.
    fn get_auto_increment(&self) -> &'static str {
        "auto_increment"
    }

    /// Writes a value into the SQL text instead of binding it.
    ///
    /// Text is quoted through [`DefaultQueryCompiler::sanitize_string_literal`]. Bytes, floats
    /// that are not finite, and the JSON, UUID, and date variants have no literal form and return
    /// [`Error::InvalidImmediateValue`].
    fn append_immediate_value(&self, sql: &mut String, value: &Value) -> Result<()> {
        match value {
            Value::Null => sql.push_str("null"),
            Value::Bool(v) => sql.push_str(if *v { "true" } else { "false" }),
            Value::I64(v) => {
                let _ = write!(sql, "{v}");
            }
            Value::F64(v) if v.is_finite() => {
                let _ = write!(sql, "{v}");
            }
            Value::Text(v) => self.append_string_literal(sql, v),
            // Bytes, non-finite floats, and the feature-gated variants have no literal form.
            _ => {
                return Err(Error::InvalidImmediateValue {
                    value: format!("{value:?}"),
                });
            }
        }
        Ok(())
    }

    /// Returns an error for a clause the database cannot run; `compile` returns it instead of SQL
    /// the database would reject. Every clause is accepted by default; a dialect matches the ones
    /// it refuses and answers [`Clause::unsupported_by`] with its name, and accepts the rest
    /// (`Clause` can grow, so keep a `_` arm).
    fn check_clause(&self, _clause: Clause) -> Result<()> {
        Ok(())
    }

    /// Whether a JSON reference (`"doc"->'k'`, `"doc"->>'$."k"'`) is written inside parentheses. A
    /// database whose `->` binds looser than a comparison needs them, or `"doc"->'k' = $1` reads
    /// as `"doc"->('k' = $1)`. The default writes none.
    ///
    /// Since v0.6.0.
    fn parenthesize_json_reference(&self) -> bool {
        false
    }

    /// The data type that `cast(.. as <type>)` names for a `data_type` of the cast node, for a
    /// database whose `cast` accepts other names than its column types: MySQL casts to `char`,
    /// not `text`. The default is the name as given. Only a data type from the fixed list is
    /// passed in, so the result is written as returned: it must be a type name and nothing else.
    ///
    /// Since v0.3.0.
    fn get_cast_data_type(&self, data_type: &str) -> String {
        data_type.to_owned()
    }

    /// Writes what stands for an insert with no columns and no rows, after the table: the default
    /// is `default values`, and MySQL has no such clause, so it writes `() values ()`.
    ///
    /// Since v0.3.0.
    fn visit_default_values(&self, sql: &mut String) {
        sql.push_str("default values");
    }

    /// Whether `create index` writes `using <method>` before `on <table>`, as MySQL requires,
    /// instead of after the table, as Postgres does.
    ///
    /// Since v0.3.0.
    fn index_using_before_on(&self) -> bool {
        false
    }

    /// The text before the options and the format of an `explain`: Postgres writes
    /// `explain (analyze, format json) ..`, so the default is `(`.
    ///
    /// Since v0.5.0.
    fn get_left_explain_options_wrapper(&self) -> &'static str {
        "("
    }

    /// The text between `format` and its value in an `explain`: a space for Postgres, `=` for
    /// MySQL. The default is a space.
    ///
    /// Since v0.5.0.
    fn get_explain_option_assignment(&self) -> &'static str {
        " "
    }

    /// The text between the options and the format of an `explain`: `, ` for Postgres, a space for
    /// MySQL. The default is `, `.
    ///
    /// Since v0.5.0.
    fn get_explain_options_delimiter(&self) -> &'static str {
        ", "
    }

    /// The text after the options and the format of an `explain`; the default is `)`.
    ///
    /// Since v0.5.0.
    fn get_right_explain_options_wrapper(&self) -> &'static str {
        ")"
    }

    /// The data type a column definition or an `alter column` writes for a `data_type` of the
    /// fixed list, for a database that spells a portable name differently: SQL Server has no
    /// `text`, `boolean`, or `uuid` column. The default is the name as given. A `cast` goes through
    /// [`DefaultQueryCompiler::get_cast_data_type`] instead. Only a data type from the fixed list
    /// is passed in, so the result is written as returned: it must be a type name and nothing
    /// else.
    ///
    /// Since v0.7.0.
    fn get_column_data_type(&self, data_type: &str) -> String {
        data_type.to_owned()
    }

    /// Whether `limit` and `offset` are written as `offset <n> rows fetch next <n> rows only`, the
    /// only paging T-SQL has that works in a subquery and a set operation. A limit with no offset
    /// writes `offset 0 rows`, an offset with no limit writes no `fetch`, and a query with no
    /// `order by` gets `order by (select null)`, because `offset` is valid only after an `order
    /// by`. A set operation or a `select distinct` gets `order by 1` instead, since the server
    /// rejects `(select null)` there. [`Clause::OffsetWithoutLimit`] is not checked then. The default writes `limit` and
    /// `offset`.
    ///
    /// Since v0.7.0.
    fn paginate_with_offset_fetch(&self) -> bool {
        false
    }

    /// Whether `returning` is written as T-SQL's `output`: in the middle of the statement (after
    /// the column list of an insert, after the `set` list of an update, after the target of a
    /// delete, and after the last `when` of a merge), with every column prefixed by `inserted.`
    /// (`deleted.` in a delete), and `*` as `inserted.*`. A column keeps no table qualifier. The
    /// default writes `returning` at the end.
    ///
    /// Since v0.7.0.
    fn returning_as_output(&self) -> bool {
        false
    }

    /// Whether a recursive `with` writes the `recursive` keyword. T-SQL recurses without it and
    /// rejects it. The default writes it.
    ///
    /// Since v0.7.0.
    fn recursive_keyword(&self) -> bool {
        true
    }

    /// The keyword that starts the extra tables of a `delete`: `using` by default, and T-SQL's
    /// second `from`.
    ///
    /// Since v0.7.0.
    fn get_delete_using_keyword(&self) -> &'static str {
        "using"
    }

    /// The text that ends a `merge` statement, after its last clause: nothing by default, and `;`
    /// for T-SQL, which requires it.
    ///
    /// Since v0.7.0.
    fn get_merge_terminator(&self) -> &'static str {
        ""
    }

    /// The keyword before a column an `alter table` adds, with its trailing space: `add column `
    /// by default, `add ` for T-SQL.
    ///
    /// Since v0.7.0.
    fn get_add_column_keyword(&self) -> &'static str {
        "add column "
    }

    /// Whether the columns an `alter table` adds in a row share one
    /// [`get_add_column_keyword`](DefaultQueryCompiler::get_add_column_keyword), as T-SQL's
    /// `add "a" int, "b" int` does. The default repeats the keyword for each column.
    ///
    /// Since v0.7.0.
    fn add_columns_share_keyword(&self) -> bool {
        false
    }

    /// The text between `alter column "c"` and the new data type, with its trailing space: `type `
    /// by default, nothing for T-SQL.
    ///
    /// Since v0.7.0.
    fn get_alter_column_type_keyword(&self) -> &'static str {
        "type "
    }

    /// Whether `union`, `intersect`, and `except` without `all` write `distinct`. ClickHouse
    /// refuses a bare `union`, and keeps duplicates after a bare `intersect` or `except`. The
    /// default writes the operator alone.
    ///
    /// Since v0.9.0.
    fn set_operations_write_distinct(&self) -> bool {
        false
    }

    /// Whether a set operation with an `order by`, a `limit`, or an `offset` is written as
    /// `select * from (<set operation>) order by .. limit ..`, for a database that gives those
    /// clauses to the last query of the set operation, as ClickHouse does. A `with` stays in
    /// front. The `order by` can then name only selected columns, without their table. The default
    /// writes the clauses after the set operation.
    ///
    /// Since v0.9.0.
    fn wrap_ordered_set_operations(&self) -> bool {
        false
    }

    /// Whether an `update` is written as ClickHouse's `alter table <table> update <column> =
    /// <value>, .. where ..`. An `update` and a `delete` then name the columns of their table
    /// without it, because ClickHouse 26.3 does not find `"wizard"."id"` there. The default writes
    /// `update <table> set ..` and the columns as given.
    ///
    /// Since v0.9.0.
    fn update_as_alter_table(&self) -> bool {
        false
    }

    /// Whether an `update` or a `delete` with no condition writes `where true`, for a database
    /// that requires a `where`, as ClickHouse does. The default writes nothing.
    ///
    /// Since v0.9.0.
    fn write_where_true(&self) -> bool {
        false
    }

    /// Whether `rename_to` in an `alter table` is written as `rename table <table> to <name>`. The
    /// default writes `alter table <table> rename to <name>`.
    ///
    /// Since v0.9.0.
    fn rename_table_statement(&self) -> bool {
        false
    }

    /// Writes the `default` keyword of an insert row.
    fn visit_default_insert_value(&self, sql: &mut String) {
        sql.push_str("default");
    }
}

impl<T: DefaultQueryCompiler + Send + Sync> QueryCompiler for T {
    fn compile_query(&self, node: &RootNode, query_id: QueryId) -> Result<CompiledQuery> {
        let mut printer = Printer {
            hooks: self,
            sql: String::new(),
            parameters: Vec::new(),
            parent: Parent::Root,
            bare_table: None,
        };
        printer.root(node)?;
        Ok(CompiledQuery {
            sql: printer.sql,
            parameters: printer.parameters,
            query: node.clone(),
            query_id,
        })
    }
}

/// The node that is about to visit the next expression. A query wraps itself in parentheses
/// unless it is the root or sits in a place that already has them, as Kysely's `parentNode` does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Parent {
    Root,
    Parens,
    Raw,
    Other,
}

struct Printer<'a, C: ?Sized> {
    hooks: &'a C,
    sql: String,
    parameters: Vec<Value>,
    parent: Parent,
    /// The table whose columns are written without it: the target of the `update` or the `delete`
    /// being printed, outside its subqueries, where the hooks ask for that.
    bare_table: Option<SchemableIdentifierNode>,
}

impl<C: DefaultQueryCompiler + ?Sized> Printer<'_, C> {
    fn append(&mut self, text: &str) {
        self.sql.push_str(text);
    }

    // Each node consumes the parent mark before it visits a child, so a child sees only the mark
    // its direct parent set.
    fn take_parent(&mut self) -> Parent {
        mem::replace(&mut self.parent, Parent::Other)
    }

    fn enter_mutation(&mut self, target: Option<&ExpressionNode>) {
        self.bare_table = match target {
            Some(ExpressionNode::Table(n)) if self.hooks.update_as_alter_table() => Some(n.table.clone()),
            _ => None,
        };
    }

    fn append_value(&mut self, value: &Value) {
        self.parameters.push(value.clone());
        let placeholder = self.hooks.get_typed_parameter_placeholder(self.parameters.len(), value);
        self.append(&placeholder);
    }

    fn list<T>(
        &mut self,
        items: &[T],
        separator: &str,
        mut each: impl FnMut(&mut Self, &T) -> Result<()>,
    ) -> Result<()> {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.append(separator);
            }
            each(self, item)?;
        }
        Ok(())
    }

    fn root(&mut self, node: &RootNode) -> Result<()> {
        let parent = self.take_parent();
        match node {
            RootNode::Select(n) => self.select_query(n, parent),
            RootNode::Insert(n) => self.insert_query(n, parent),
            RootNode::Update(n) => self.update_query(n, parent),
            RootNode::Delete(n) => self.delete_query(n, parent),
            RootNode::Merge(n) => self.merge_query(n),
            RootNode::Raw(n) => self.raw(n),
            RootNode::CreateTable(n) => self.create_table(n),
            RootNode::AlterTable(n) => self.alter_table(n),
            RootNode::DropTable(n) => self.drop_table(n),
            RootNode::CreateIndex(n) => self.create_index(n),
            RootNode::DropIndex(n) => self.drop_index(n),
        }
    }

    fn expression(&mut self, node: &ExpressionNode) -> Result<()> {
        let parent = self.take_parent();
        match node {
            ExpressionNode::Alias(n) => self.alias(n),
            ExpressionNode::And(n) => {
                self.expression(&n.left)?;
                self.append(" and ");
                self.expression(&n.right)
            }
            ExpressionNode::Or(n) => {
                self.expression(&n.left)?;
                self.append(" or ");
                self.expression(&n.right)
            }
            ExpressionNode::Parens(n) => {
                self.append("(");
                self.parent = Parent::Parens;
                self.expression(&n.node)?;
                self.append(")");
                Ok(())
            }
            ExpressionNode::BinaryOperation(n) => self.binary_operation(n),
            ExpressionNode::UnaryOperation(n) => self.unary_operation(n),
            ExpressionNode::Value(n) => self.value(n),
            ExpressionNode::ValueList(n) => {
                self.append("(");
                self.list(&n.values, ", ", |s, v| s.expression(v))?;
                self.append(")");
                Ok(())
            }
            ExpressionNode::PrimitiveValueList(n) => {
                self.primitive_value_list(n);
                Ok(())
            }
            ExpressionNode::Reference(n) => self.reference(n),
            ExpressionNode::Column(n) => {
                self.identifier(&n.column);
                Ok(())
            }
            ExpressionNode::Identifier(n) => {
                self.identifier(n);
                Ok(())
            }
            ExpressionNode::Table(n) => {
                self.table(n);
                Ok(())
            }
            ExpressionNode::SelectAll(_) => {
                self.append("*");
                Ok(())
            }
            ExpressionNode::DefaultInsertValue(_) => {
                self.hooks.visit_default_insert_value(&mut self.sql);
                Ok(())
            }
            ExpressionNode::Raw(n) => self.raw(n),
            ExpressionNode::SelectQuery(n) => self.select_query(n, parent),
            ExpressionNode::DataType(n) => {
                let name = self.hooks.get_column_data_type(n.data_type());
                self.append(&name);
                Ok(())
            }
            ExpressionNode::Cast(n) => {
                self.append("cast(");
                self.expression(&n.node)?;
                self.append(" as ");
                match &*n.data_type {
                    ExpressionNode::DataType(data_type) => {
                        let name = self.hooks.get_cast_data_type(data_type.data_type());
                        self.append(&name);
                    }
                    data_type => self.expression(data_type)?,
                }
                self.append(")");
                Ok(())
            }
            ExpressionNode::Function(n) => {
                self.function_name(&n.func)?;
                self.append("(");
                self.list(&n.arguments, ", ", |s, a| s.expression(a))?;
                self.append(")");
                Ok(())
            }
            ExpressionNode::AggregateFunction(n) => self.aggregate_function(n),
            ExpressionNode::Case(n) => self.case(n),
            ExpressionNode::OrderByItem(n) => self.order_by_item(n),
            ExpressionNode::JsonReference(n) => self.json_reference(n),
        }
    }

    /// Writes a function name as it is, unquoted, after checking that it cannot carry SQL.
    fn function_name(&mut self, name: &str) -> Result<()> {
        if !is_function_name(name) {
            return Err(Error::InvalidFunctionName { name: name.to_owned() });
        }
        self.append(name);
        Ok(())
    }

    fn aggregate_function(&mut self, node: &AggregateFunctionNode) -> Result<()> {
        self.function_name(&node.func)?;
        self.append("(");
        if node.distinct {
            self.append("distinct ");
        }
        for argument in &node.aggregated {
            if matches!(
                argument,
                ExpressionNode::Reference(ReferenceNode {
                    column: ReferenceColumn::SelectAll(_),
                    table: Some(_),
                })
            ) {
                self.hooks.check_clause(Clause::TableWildcardArgument)?;
            }
        }
        self.list(&node.aggregated, ", ", |s, a| s.expression(a))?;
        if let Some(n) = &node.order_by {
            self.append(" order by ");
            self.list(&n.items, ", ", |s, item| s.order_by_item(item))?;
        }
        self.append(")");
        if let Some(n) = &node.within_group {
            self.hooks.check_clause(Clause::WithinGroup)?;
            self.append(" within group (order by ");
            self.list(&n.items, ", ", |s, item| s.order_by_item(item))?;
            self.append(")");
        }
        if let Some(n) = &node.filter {
            self.hooks.check_clause(Clause::FilterWhere)?;
            self.append(" filter(");
            self.where_(n)?;
            self.append(")");
        }
        if let Some(n) = &node.over {
            self.append(" over(");
            if let Some(partition_by) = &n.partition_by {
                self.append("partition by ");
                self.list(&partition_by.items, ", ", |s, item| s.expression(&item.partition_by))?;
                if n.order_by.is_some() {
                    self.append(" ");
                }
            }
            if let Some(order_by) = &n.order_by {
                self.append("order by ");
                self.list(&order_by.items, ", ", |s, item| s.order_by_item(item))?;
            }
            self.append(")");
        }
        Ok(())
    }

    fn case(&mut self, node: &CaseNode) -> Result<()> {
        if node.when.is_empty() {
            return Err(Error::InvalidCase {
                message: "a case needs at least one `when`".to_owned(),
            });
        }
        self.append("case");
        if let Some(value) = &node.value {
            self.append(" ");
            self.expression(value)?;
        }
        self.append(" ");
        self.list(&node.when, " ", |s, when| {
            let Some(result) = &when.result else {
                return Err(Error::InvalidCase {
                    message: "a `when` needs a `then`".to_owned(),
                });
            };
            s.append("when ");
            s.expression(&when.condition)?;
            s.append(" then ");
            s.expression(result)
        })?;
        if let Some(else_) = &node.else_ {
            self.append(" else ");
            self.expression(else_)?;
        }
        self.append(" end");
        if node.is_statement {
            self.append(" case");
        }
        Ok(())
    }

    fn select_query(&mut self, node: &SelectQueryNode, parent: Parent) -> Result<()> {
        if node.selections.is_empty() {
            return Err(Error::EmptySelection {
                table: node
                    .from
                    .as_ref()
                    .and_then(|from| from.froms.first())
                    .map(table_name)
                    .unwrap_or_default(),
            });
        }
        if let (Parent::Root, Some(n)) = (parent, &node.explain) {
            self.explain(n)?;
        }
        let wrap = !matches!(parent, Parent::Root | Parent::Parens);
        if wrap {
            self.append("(");
        }
        // A subquery reads tables of its own.
        let bare_table = self.bare_table.take();
        if let Some(n) = &node.with {
            self.with(n)?;
            self.append(" ");
        }
        let wrap_set = self.hooks.wrap_ordered_set_operations()
            && !node.set_operations.is_empty()
            && (node.order_by.is_some() || node.limit.is_some() || node.offset.is_some());
        if wrap_set {
            self.append("select * from (");
        }
        self.append("select ");
        if !node.distinct_on.is_empty() {
            self.hooks.check_clause(Clause::DistinctOn)?;
            self.append("distinct on (");
            self.list(&node.distinct_on, ", ", |s, n| s.expression(n))?;
            self.append(") ");
        }
        for modifier in &node.front_modifiers {
            self.select_modifier(modifier.modifier)?;
            self.append(" ");
        }
        self.list(&node.selections, ", ", |s, n| s.selection(n))?;
        if let Some(from) = &node.from {
            self.append(" ");
            self.from(from)?;
        }
        if !node.joins.is_empty() {
            self.append(" ");
            self.list(&node.joins, " ", |s, n| s.join(n))?;
        }
        if let Some(n) = &node.where_ {
            self.append(" ");
            self.where_(n)?;
        }
        if let Some(n) = &node.group_by {
            self.append(" group by ");
            self.list(&n.items, ", ", |s, item| s.expression(&item.group_by))?;
        }
        if let Some(n) = &node.having {
            self.append(" having ");
            self.expression(&n.having)?;
        }
        for n in &node.set_operations {
            self.append(" ");
            self.set_operation(n)?;
        }
        if wrap_set {
            self.append(")");
        }
        if let Some(n) = &node.order_by {
            self.append(" order by ");
            self.list(&n.items, ", ", |s, item| s.order_by_item(item))?;
        }
        if self.hooks.paginate_with_offset_fetch() {
            self.offset_fetch(node)?;
        } else {
            if let Some(n) = &node.limit {
                self.append(" limit ");
                self.expression(&n.limit)?;
            }
            if let Some(n) = &node.offset {
                if node.limit.is_none() {
                    self.hooks.check_clause(Clause::OffsetWithoutLimit)?;
                }
                self.append(" offset ");
                self.expression(&n.offset)?;
            }
        }
        // Lock strengths come before `nowait` and `skip locked`, whatever order they were called in.
        let mut end_modifiers: Vec<_> = node.end_modifiers.iter().map(|n| n.modifier).collect();
        end_modifiers.sort_by_key(|m| matches!(m, SelectModifier::NoWait | SelectModifier::SkipLocked));
        for modifier in end_modifiers {
            self.append(" ");
            self.select_modifier(modifier)?;
        }
        self.raw_end_modifiers(&node.raw_end_modifiers)?;
        if wrap {
            self.append(")");
        }
        self.bare_table = bare_table;
        Ok(())
    }

    /// `limit` and `offset` as T-SQL's `offset .. rows fetch next .. rows only`.
    fn offset_fetch(&mut self, node: &SelectQueryNode) -> Result<()> {
        if node.limit.is_none() && node.offset.is_none() {
            return Ok(());
        }
        if node.order_by.is_none() {
            // `(select null)` is an error (104, 145) where the order must name a selected column.
            let selected = !node.set_operations.is_empty()
                || node
                    .front_modifiers
                    .iter()
                    .any(|m| m.modifier == SelectModifier::Distinct);
            self.append(if selected {
                " order by 1"
            } else {
                " order by (select null)"
            });
        }
        self.append(" offset ");
        match &node.offset {
            Some(n) => self.expression(&n.offset)?,
            None => self.append("0"),
        }
        self.append(" rows");
        if let Some(n) = &node.limit {
            self.append(" fetch next ");
            self.expression(&n.limit)?;
            self.append(" rows only");
        }
        Ok(())
    }

    /// The `explain` of a query that is the root of the statement, and the space after it.
    fn explain(&mut self, node: &ExplainNode) -> Result<()> {
        self.append("explain");
        if node.options.is_some() || node.format.is_some() {
            if node.format.is_some() {
                self.hooks.check_clause(Clause::ExplainFormat)?;
            }
            self.append(" ");
            self.append(self.hooks.get_left_explain_options_wrapper());
            if let Some(options) = &node.options {
                self.expression(options)?;
                if node.format.is_some() {
                    self.append(self.hooks.get_explain_options_delimiter());
                }
            }
            if let Some(format) = node.format {
                self.append("format");
                self.append(self.hooks.get_explain_option_assignment());
                self.append(format.as_str());
            }
            self.append(self.hooks.get_right_explain_options_wrapper());
        }
        self.append(" ");
        Ok(())
    }

    /// The SQL `modify_end` added, each after a space.
    fn raw_end_modifiers(&mut self, modifiers: &[ExpressionNode]) -> Result<()> {
        for modifier in modifiers {
            self.append(" ");
            self.expression(modifier)?;
        }
        Ok(())
    }

    fn select_modifier(&mut self, modifier: SelectModifier) -> Result<()> {
        if !matches!(modifier, SelectModifier::Distinct) {
            self.hooks.check_clause(Clause::RowLock)?;
        }
        if matches!(modifier, SelectModifier::ForNoKeyUpdate | SelectModifier::ForKeyShare) {
            self.hooks.check_clause(Clause::KeyRowLock)?;
        }
        if matches!(modifier, SelectModifier::ForShare) {
            self.hooks.check_clause(Clause::ForShare)?;
        }
        self.append(match modifier {
            SelectModifier::Distinct => "distinct",
            SelectModifier::ForUpdate => "for update",
            SelectModifier::ForNoKeyUpdate => "for no key update",
            SelectModifier::ForShare => "for share",
            SelectModifier::ForKeyShare => "for key share",
            SelectModifier::NoWait => "nowait",
            SelectModifier::SkipLocked => "skip locked",
        });
        Ok(())
    }

    fn on_conflict(&mut self, node: &OnConflictNode) -> Result<()> {
        let invalid = |message: &str| Error::InvalidOnConflict {
            message: message.to_owned(),
        };
        let targets = usize::from(!node.columns.is_empty())
            + usize::from(node.constraint.is_some())
            + usize::from(node.index_expression.is_some());
        if targets > 1 {
            return Err(invalid(
                "the target is one of columns, a constraint, or an expression, not several",
            ));
        }
        match (&node.updates, node.do_nothing) {
            (None, false) => return Err(invalid("an `on conflict` needs `do_nothing` or `do_update_set`")),
            (Some(_), true) => return Err(invalid("`do_nothing` and `do_update_set` exclude each other")),
            (Some(updates), false) if updates.is_empty() => {
                return Err(invalid("`do_update_set` needs at least one `set`"));
            }
            _ => {}
        }
        self.hooks.check_clause(Clause::OnConflict)?;
        self.append("on conflict");
        if !node.columns.is_empty() {
            self.append(" (");
            self.column_names(&node.columns);
            self.append(")");
        } else if let Some(constraint) = &node.constraint {
            self.hooks.check_clause(Clause::OnConstraint)?;
            self.append(" on constraint ");
            self.identifier(constraint);
        } else if let Some(expression) = &node.index_expression {
            self.append(" (");
            self.expression(expression)?;
            self.append(")");
        }
        if let Some(n) = &node.index_where {
            self.append(" ");
            self.where_(n)?;
        }
        if node.do_nothing {
            self.append(" do nothing");
        } else if let Some(updates) = &node.updates {
            self.append(" do update set ");
            self.list(updates, ", ", |s, n| {
                s.expression(&n.column)?;
                s.append(" = ");
                s.expression(&n.value)
            })?;
            if let Some(n) = &node.update_where {
                self.append(" ");
                self.where_(n)?;
            }
        }
        Ok(())
    }

    fn insert_query(&mut self, node: &InsertQueryNode, parent: Parent) -> Result<()> {
        let has_rows = node.values.as_ref().is_some_and(|v| !v.values.is_empty()) || node.expression.is_some();
        if !node.default_values && !has_rows {
            return Err(Error::EmptyInsert {
                table: node.into.as_ref().map(|t| schemable_name(&t.table)).unwrap_or_default(),
            });
        }
        if let (Parent::Root, Some(n)) = (parent, &node.explain) {
            self.explain(n)?;
        }
        let output = self.hooks.returning_as_output();
        let wrap = !matches!(parent, Parent::Root | Parent::Parens | Parent::Raw);
        if wrap {
            self.append("(");
        }
        if let Some(n) = &node.with {
            self.hooks.check_clause(Clause::WithBeforeInsert)?;
            self.with(n)?;
            self.append(" ");
        }
        if node.replace {
            self.hooks.check_clause(Clause::ReplaceInto)?;
            self.append("replace");
        } else {
            self.append("insert");
        }
        if let Some(or_action) = &node.or_action {
            self.hooks.check_clause(Clause::InsertOrAction)?;
            if matches!(or_action.action, OrAction::Abort | OrAction::Fail | OrAction::Rollback) {
                self.hooks.check_clause(Clause::InsertOrAbortFailRollback)?;
            }
            self.append(" or ");
            self.append(or_action.action.as_str());
        }
        if node.ignore {
            self.hooks.check_clause(Clause::InsertIgnore)?;
            self.append(" ignore");
        }
        if let Some(into) = &node.into {
            self.append(" into ");
            self.table(into);
        }
        if !node.columns.is_empty() {
            self.append(" (");
            self.list(&node.columns, ", ", |s, c| {
                s.identifier(&c.column);
                Ok(())
            })?;
            self.append(")");
        }
        if output && let Some(n) = &node.returning {
            self.hooks.check_clause(Clause::InsertReturning)?;
            self.append(" ");
            self.returning(n, "inserted.")?;
        }
        if let Some(values) = &node.values {
            self.append(" values ");
            self.list(&values.values, ", ", |s, item| match item {
                ValuesItemNode::ValueList(n) => {
                    s.append("(");
                    s.list(&n.values, ", ", |s, v| s.expression(v))?;
                    s.append(")");
                    Ok(())
                }
                ValuesItemNode::PrimitiveValueList(n) => {
                    s.primitive_value_list(n);
                    Ok(())
                }
            })?;
        }
        if let Some(expression) = &node.expression {
            self.append(" ");
            // The query of `insert ... select` takes no parentheses.
            self.parent = Parent::Parens;
            self.expression(expression)?;
        }
        if node.default_values {
            self.append(" ");
            self.hooks.visit_default_values(&mut self.sql);
        }
        if let Some(n) = &node.on_conflict {
            self.append(" ");
            self.on_conflict(n)?;
        }
        if let Some(n) = &node.on_duplicate_key {
            self.hooks.check_clause(Clause::OnDuplicateKeyUpdate)?;
            self.append(" on duplicate key update ");
            self.list(&n.updates, ", ", |s, n| {
                s.expression(&n.column)?;
                s.append(" = ");
                s.expression(&n.value)
            })?;
        }
        if !output && let Some(n) = &node.returning {
            self.hooks.check_clause(Clause::InsertReturning)?;
            self.append(" ");
            self.returning(n, "")?;
        }
        self.raw_end_modifiers(&node.end_modifiers)?;
        if wrap {
            self.append(")");
        }
        Ok(())
    }

    fn update_query(&mut self, node: &UpdateQueryNode, parent: Parent) -> Result<()> {
        if node.updates.is_empty() {
            return Err(Error::EmptyUpdate {
                table: node.tables.first().map(table_name).unwrap_or_default(),
            });
        }
        if let (Parent::Root, Some(n)) = (parent, &node.explain) {
            self.explain(n)?;
        }
        let output = self.hooks.returning_as_output();
        let wrap = !matches!(parent, Parent::Root | Parent::Parens | Parent::Raw);
        if wrap {
            self.append("(");
        }
        if let Some(n) = &node.with {
            self.with(n)?;
            self.append(" ");
        }
        let alter = self.hooks.update_as_alter_table();
        self.append(if alter { "alter table " } else { "update " });
        if node.tables.len() > 1 {
            self.hooks.check_clause(Clause::MultiTableUpdate)?;
        }
        if !node.tables.is_empty() {
            self.list(&node.tables, ", ", |s, t| s.expression(t))?;
            self.append(" ");
        }
        self.append(if alter { "update " } else { "set " });
        self.enter_mutation(node.tables.first());
        self.list(&node.updates, ", ", |s, n| {
            s.expression(&n.column)?;
            s.append(" = ");
            s.expression(&n.value)
        })?;
        if output && let Some(n) = &node.returning {
            self.hooks.check_clause(Clause::UpdateReturning)?;
            self.append(" ");
            self.returning(n, "inserted.")?;
        }
        if let Some(n) = &node.from {
            self.hooks.check_clause(Clause::UpdateFrom)?;
            self.append(" ");
            self.from(n)?;
        } else if !node.joins.is_empty() {
            return Err(Error::InvalidJoin {
                message: "a join in an update needs `from` first".to_owned(),
            });
        }
        if !node.joins.is_empty() {
            self.append(" ");
            self.list(&node.joins, " ", |s, n| s.join(n))?;
        }
        if let Some(n) = &node.where_ {
            self.append(" ");
            self.where_(n)?;
        } else if self.hooks.write_where_true() {
            self.append(" where true");
        }
        if !output && let Some(n) = &node.returning {
            self.hooks.check_clause(Clause::UpdateReturning)?;
            self.append(" ");
            self.returning(n, "")?;
        }
        if node.order_by.is_some() || node.limit.is_some() {
            self.hooks.check_clause(Clause::UpdateOrderByLimit)?;
            self.order_by_and_limit(node.order_by.as_ref(), node.limit.as_ref())?;
        }
        self.raw_end_modifiers(&node.end_modifiers)?;
        if wrap {
            self.append(")");
        }
        Ok(())
    }

    fn merge_query(&mut self, node: &MergeQueryNode) -> Result<()> {
        self.hooks.check_clause(Clause::MergeInto)?;
        if node.whens.is_empty() {
            return Err(Error::InvalidMerge {
                message: "a merge needs at least one `when`".to_owned(),
            });
        }
        if let Some(n) = &node.with {
            self.with(n)?;
            self.append(" ");
        }
        self.append("merge into ");
        self.expression(&node.into)?;
        self.append(" ");
        self.join(&node.using)?;
        for when in &node.whens {
            self.append(match when.matched {
                MergeMatch::Matched => " when matched",
                MergeMatch::NotMatched => " when not matched",
                MergeMatch::NotMatchedBySource => " when not matched by source",
            });
            if let Some(condition) = &when.condition {
                self.append(" and ");
                self.expression(condition)?;
            }
            self.append(" then ");
            match &when.action {
                MergeAction::Delete => self.append("delete"),
                MergeAction::DoNothing => self.append("do nothing"),
                MergeAction::Update(updates) => {
                    self.append("update set ");
                    self.list(updates, ", ", |s, n| {
                        s.expression(&n.column)?;
                        s.append(" = ");
                        s.expression(&n.value)
                    })?;
                }
                MergeAction::Insert { columns, values } => {
                    self.append("insert (");
                    self.list(columns, ", ", |s, c| {
                        s.identifier(&c.column);
                        Ok(())
                    })?;
                    self.append(") values (");
                    self.list(values, ", ", |s, v| s.expression(v))?;
                    self.append(")");
                }
            }
        }
        if let Some(n) = &node.returning {
            self.append(" ");
            self.returning(n, "inserted.")?;
        }
        self.append(self.hooks.get_merge_terminator());
        Ok(())
    }

    fn delete_query(&mut self, node: &DeleteQueryNode, parent: Parent) -> Result<()> {
        if let (Parent::Root, Some(n)) = (parent, &node.explain) {
            self.explain(n)?;
        }
        let output = self.hooks.returning_as_output();
        let wrap = !matches!(parent, Parent::Root | Parent::Parens | Parent::Raw);
        if wrap {
            self.append("(");
        }
        if let Some(n) = &node.with {
            self.with(n)?;
            self.append(" ");
        }
        self.append("delete ");
        if node.from.froms.len() > 1 {
            self.hooks.check_clause(Clause::MultiTableDelete)?;
        }
        self.from(&node.from)?;
        self.enter_mutation(node.from.froms.first());
        if output && let Some(n) = &node.returning {
            self.hooks.check_clause(Clause::DeleteReturning)?;
            self.append(" ");
            self.returning(n, "deleted.")?;
        }
        if let Some(n) = &node.using {
            self.hooks.check_clause(Clause::DeleteUsing)?;
            self.append(" ");
            self.append(self.hooks.get_delete_using_keyword());
            self.append(" ");
            self.list(&n.tables, ", ", |s, t| s.expression(t))?;
        } else if !node.joins.is_empty() {
            return Err(Error::InvalidJoin {
                message: "a join in a delete needs `using` first".to_owned(),
            });
        }
        if !node.joins.is_empty() {
            self.append(" ");
            self.list(&node.joins, " ", |s, n| s.join(n))?;
        }
        if let Some(n) = &node.where_ {
            self.append(" ");
            self.where_(n)?;
        } else if self.hooks.write_where_true() {
            self.append(" where true");
        }
        if !output && let Some(n) = &node.returning {
            self.hooks.check_clause(Clause::DeleteReturning)?;
            self.append(" ");
            self.returning(n, "")?;
        }
        if node.order_by.is_some() || node.limit.is_some() {
            self.hooks.check_clause(Clause::DeleteOrderByLimit)?;
            self.order_by_and_limit(node.order_by.as_ref(), node.limit.as_ref())?;
        }
        self.raw_end_modifiers(&node.end_modifiers)?;
        if wrap {
            self.append(")");
        }
        Ok(())
    }

    /// The `order by` and `limit` that end an `update` or a `delete`.
    fn order_by_and_limit(&mut self, order_by: Option<&OrderByNode>, limit: Option<&LimitNode>) -> Result<()> {
        if let Some(n) = order_by {
            self.append(" order by ");
            self.list(&n.items, ", ", |s, item| s.order_by_item(item))?;
        }
        if let Some(n) = limit {
            self.append(" limit ");
            self.expression(&n.limit)?;
        }
        Ok(())
    }

    fn create_table(&mut self, node: &CreateTableNode) -> Result<()> {
        self.append("create ");
        if !node.front_modifiers.is_empty() {
            self.list(&node.front_modifiers, " ", |s, n| s.expression(n))?;
            self.append(" ");
        }
        if node.temporary {
            self.hooks.check_clause(Clause::TemporaryTable)?;
            self.append("temporary ");
        }
        self.append("table ");
        if node.if_not_exists {
            self.hooks.check_clause(Clause::CreateTableIfNotExists)?;
            self.append("if not exists ");
        }
        self.table(&node.table);
        if node.select_query.is_none() {
            self.append(" (");
            self.list(&node.columns, ", ", |s, n| s.column_definition(n))?;
            if !node.constraints.is_empty() {
                self.append(", ");
                self.list(&node.constraints, ", ", |s, n| s.constraint(n))?;
            }
            self.append(")");
        }
        if let Some(on_commit) = node.on_commit {
            self.append(" on commit ");
            self.append(on_commit.as_str());
        }
        if !node.end_modifiers.is_empty() {
            self.append(" ");
            self.list(&node.end_modifiers, " ", |s, n| s.expression(n))?;
        }
        if let Some(select_query) = &node.select_query {
            self.append(" as ");
            // The query of `create table ... as` takes no parentheses.
            self.parent = Parent::Parens;
            self.expression(select_query)?;
        }
        Ok(())
    }

    fn column_definition(&mut self, node: &ColumnDefinitionNode) -> Result<()> {
        if node.if_not_exists {
            self.append("if not exists ");
        }
        self.identifier(&node.column.column);
        self.append(" ");
        self.expression(&node.data_type)?;
        if node.unsigned {
            self.hooks.check_clause(Clause::Unsigned)?;
            self.append(" unsigned");
        }
        if !node.front_modifiers.is_empty() {
            self.append(" ");
            self.list(&node.front_modifiers, " ", |s, n| s.expression(n))?;
        }
        if let Some(generated) = &node.generated {
            self.append(" ");
            self.generated(generated)?;
        }
        if let Some(default_to) = &node.default_to {
            self.append(" default ");
            self.expression(&default_to.default_value)?;
        }
        if node.not_null {
            self.append(" not null");
        }
        if node.unique {
            self.hooks.check_clause(Clause::Unique)?;
            self.append(" unique");
        }
        if node.nulls_not_distinct {
            self.append(" nulls not distinct");
        }
        if node.primary_key {
            self.append(" primary key");
        }
        if node.auto_increment {
            self.hooks.check_clause(Clause::AutoIncrement)?;
            self.append(" ");
            self.append(self.hooks.get_auto_increment());
        }
        if let Some(references) = &node.references {
            self.append(" ");
            self.references(references)?;
        }
        if let Some(check) = &node.check {
            self.append(" ");
            self.check_constraint(check)?;
        }
        if !node.end_modifiers.is_empty() {
            self.append(" ");
            self.list(&node.end_modifiers, " ", |s, n| s.expression(n))?;
        }
        Ok(())
    }

    fn generated(&mut self, node: &GeneratedNode) -> Result<()> {
        if node.identity {
            self.hooks.check_clause(Clause::Identity)?;
        }
        if node.stored {
            self.hooks.check_clause(Clause::StoredGeneratedColumn)?;
        }
        self.append("generated ");
        if node.always {
            self.append("always ");
        }
        if node.by_default {
            self.append("by default ");
        }
        self.append("as ");
        if node.identity {
            self.append("identity");
        }
        if let Some(expression) = &node.expression {
            self.append("(");
            self.expression(expression)?;
            self.append(")");
        }
        if node.stored {
            self.append(" stored");
        }
        Ok(())
    }

    fn references(&mut self, node: &ReferencesNode) -> Result<()> {
        self.hooks.check_clause(Clause::ForeignKey)?;
        self.append("references ");
        self.table(&node.table);
        self.append(" (");
        for (i, column) in node.columns.iter().enumerate() {
            if i > 0 {
                self.append(", ");
            }
            self.identifier(&column.column);
        }
        self.append(")");
        self.foreign_key_actions(node.on_delete, node.on_update)
    }

    fn foreign_key_actions(
        &mut self,
        on_delete: Option<OnModifyForeignAction>,
        on_update: Option<OnModifyForeignAction>,
    ) -> Result<()> {
        for (keyword, action) in [(" on delete ", on_delete), (" on update ", on_update)] {
            let Some(action) = action else { continue };
            if matches!(
                action,
                OnModifyForeignAction::Cascade | OnModifyForeignAction::SetNull | OnModifyForeignAction::SetDefault
            ) {
                self.hooks.check_clause(Clause::ForeignKeyAction)?;
            }
            self.append(keyword);
            self.append(action.as_str());
        }
        Ok(())
    }

    fn constraint(&mut self, node: &ConstraintNode) -> Result<()> {
        match node {
            ConstraintNode::PrimaryKey(n) => {
                if n.name.is_some() {
                    self.hooks.check_clause(Clause::NamedPrimaryKey)?;
                }
                self.constraint_name(n.name.as_ref());
                self.append("primary key (");
                self.column_names(&n.columns);
                self.append(")");
                self.deferrable(n.deferrable, n.initially_deferred)?;
                Ok(())
            }
            ConstraintNode::Unique(n) => {
                self.hooks.check_clause(Clause::Unique)?;
                self.constraint_name(n.name.as_ref());
                self.append("unique");
                if n.nulls_not_distinct {
                    self.append(" nulls not distinct");
                }
                self.append(" (");
                self.column_names(&n.columns);
                self.append(")");
                self.deferrable(n.deferrable, n.initially_deferred)?;
                Ok(())
            }
            ConstraintNode::Check(n) => self.check_constraint(n),
            ConstraintNode::ForeignKey(n) => {
                self.constraint_name(n.name.as_ref());
                self.append("foreign key (");
                self.column_names(&n.columns);
                self.append(") ");
                self.references(&n.references)?;
                self.foreign_key_actions(n.on_delete, n.on_update)?;
                self.deferrable(n.deferrable, n.initially_deferred)?;
                Ok(())
            }
        }
    }

    fn check_constraint(&mut self, node: &CheckConstraintNode) -> Result<()> {
        self.constraint_name(node.name.as_ref());
        self.append("check (");
        self.expression(&node.expression)?;
        self.append(")");
        Ok(())
    }

    fn constraint_name(&mut self, name: Option<&IdentifierNode>) {
        if let Some(name) = name {
            self.append("constraint ");
            self.identifier(name);
            self.append(" ");
        }
    }

    fn column_names(&mut self, columns: &[ColumnNode]) {
        for (i, column) in columns.iter().enumerate() {
            if i > 0 {
                self.append(", ");
            }
            self.identifier(&column.column);
        }
    }

    fn deferrable(&mut self, deferrable: Option<bool>, initially_deferred: Option<bool>) -> Result<()> {
        if deferrable.is_some() || initially_deferred.is_some() {
            self.hooks.check_clause(Clause::Deferrable)?;
        }
        match deferrable {
            Some(true) => self.append(" deferrable"),
            Some(false) => self.append(" not deferrable"),
            None => {}
        }
        match initially_deferred {
            Some(true) => self.append(" initially deferred"),
            Some(false) => self.append(" initially immediate"),
            None => {}
        }
        Ok(())
    }

    fn drop_table(&mut self, node: &DropTableNode) -> Result<()> {
        self.append("drop ");
        if node.temporary {
            self.append("temporary ");
        }
        self.append("table ");
        if node.if_exists {
            self.append("if exists ");
        }
        self.table(&node.table);
        if node.cascade {
            self.append(" cascade");
        }
        Ok(())
    }

    fn alter_table(&mut self, node: &AlterTableNode) -> Result<()> {
        if let Some(rename_to) = &node.rename_to
            && self.hooks.rename_table_statement()
        {
            // Nothing else can stand beside `rename_to` in one `alter table`.
            self.append("rename table ");
            self.table(&node.table);
            self.append(" to ");
            self.table(rename_to);
            return Ok(());
        }
        self.append("alter table ");
        self.table(&node.table);
        self.append(" ");
        if let Some(rename_to) = &node.rename_to {
            self.append("rename to ");
            self.table(rename_to);
        }
        if let Some(schema) = &node.set_schema {
            self.append("set schema ");
            self.identifier(schema);
        }
        if let Some(add) = &node.add_constraint {
            self.append("add ");
            self.constraint(&add.constraint)?;
        }
        if let Some(drop) = &node.drop_constraint {
            self.append("drop constraint ");
            if drop.if_exists {
                self.append("if exists ");
            }
            self.identifier(&drop.constraint_name);
            match drop.modifier {
                Some(DropConstraintModifier::Cascade) => self.append(" cascade"),
                Some(DropConstraintModifier::Restrict) => self.append(" restrict"),
                None => {}
            }
        }
        if let Some(rename) = &node.rename_constraint {
            self.append("rename constraint ");
            self.identifier(&rename.old_name);
            self.append(" to ");
            self.identifier(&rename.new_name);
        }
        let share_add = self.hooks.add_columns_share_keyword();
        let mut after_add = false;
        for (i, n) in node.column_alterations.iter().enumerate() {
            if i > 0 {
                self.append(", ");
            }
            self.column_alteration(n, share_add && after_add)?;
            after_add = matches!(n, AlterTableColumnAlterationNode::AddColumn(_));
        }
        if let Some(index) = &node.add_index {
            self.hooks.check_clause(Clause::AddIndex)?;
            self.append("add ");
            if index.unique {
                self.hooks.check_clause(Clause::Unique)?;
                self.append("unique ");
            }
            self.append("index ");
            self.identifier(&index.name);
            if !index.columns.is_empty() {
                self.append(" (");
                self.list(&index.columns, ", ", |s, n| s.expression(n))?;
                self.append(")");
            }
            if let Some(using) = &index.using {
                self.append(" using ");
                self.raw(using)?;
            }
        }
        Ok(())
    }

    /// One alteration of an `alter table`; `continues_add` is true for a column added right after
    /// another, which writes no keyword of its own.
    fn column_alteration(&mut self, node: &AlterTableColumnAlterationNode, continues_add: bool) -> Result<()> {
        match node {
            AlterTableColumnAlterationNode::AddColumn(n) => {
                if !continues_add {
                    self.append(self.hooks.get_add_column_keyword());
                }
                self.column_definition(&n.column)
            }
            AlterTableColumnAlterationNode::DropColumn(n) => {
                self.append("drop column ");
                if n.if_exists {
                    self.append("if exists ");
                }
                self.identifier(&n.column.column);
                Ok(())
            }
            AlterTableColumnAlterationNode::RenameColumn(n) => {
                self.append("rename column ");
                self.identifier(&n.column.column);
                self.append(" to ");
                self.identifier(&n.rename_to.column);
                Ok(())
            }
            AlterTableColumnAlterationNode::ModifyColumn(n) => {
                self.hooks.check_clause(Clause::ModifyColumn)?;
                self.append("modify column ");
                self.column_definition(&n.column)
            }
            AlterTableColumnAlterationNode::AlterColumn(n) => {
                self.append("alter column ");
                self.identifier(&n.column.column);
                self.append(" ");
                if let Some(data_type) = &n.data_type {
                    self.append(self.hooks.get_alter_column_type_keyword());
                    self.expression(data_type)?;
                }
                if let Some(default) = &n.set_default {
                    self.append("set default ");
                    self.expression(default)?;
                }
                if n.drop_default {
                    self.append("drop default");
                }
                if n.set_not_null {
                    self.append("set not null");
                }
                if n.drop_not_null {
                    self.append("drop not null");
                }
                Ok(())
            }
        }
    }

    fn create_index(&mut self, node: &CreateIndexNode) -> Result<()> {
        self.append("create ");
        if node.unique {
            self.hooks.check_clause(Clause::Unique)?;
            self.append("unique ");
        }
        self.append("index ");
        if node.if_not_exists {
            self.hooks.check_clause(Clause::CreateIndexIfNotExists)?;
            self.append("if not exists ");
        }
        self.identifier(&node.name);
        let using_first = self.hooks.index_using_before_on();
        if using_first && let Some(using) = &node.using {
            self.append(" using ");
            self.raw(using)?;
        }
        if let Some(table) = &node.table {
            self.append(" on ");
            self.table(table);
        }
        if !using_first && let Some(using) = &node.using {
            self.append(" using ");
            self.raw(using)?;
        }
        if !node.columns.is_empty() {
            self.append(" (");
            self.list(&node.columns, ", ", |s, n| s.expression(n))?;
            self.append(")");
        }
        if node.nulls_not_distinct {
            self.append(" nulls not distinct");
        }
        if let Some(where_) = &node.where_ {
            self.hooks.check_clause(Clause::PartialIndex)?;
            self.append(" ");
            self.where_(where_)?;
        }
        Ok(())
    }

    fn drop_index(&mut self, node: &DropIndexNode) -> Result<()> {
        self.append("drop index ");
        if node.if_exists {
            self.hooks.check_clause(Clause::DropIndexIfExists)?;
            self.append("if exists ");
        }
        if let Some(schema) = &node.name.schema {
            self.identifier(schema);
            self.append(".");
        }
        self.identifier(&node.name.identifier);
        if let Some(table) = &node.table {
            self.append(" on ");
            self.table(table);
        }
        if node.cascade {
            self.append(" cascade");
        }
        Ok(())
    }

    fn with(&mut self, node: &WithNode) -> Result<()> {
        self.append("with ");
        if node.recursive && self.hooks.recursive_keyword() {
            self.append("recursive ");
        }
        self.list(&node.expressions, ", ", |s, n| {
            s.table(&n.name.table);
            if !n.name.columns.is_empty() {
                s.append("(");
                s.column_names(&n.name.columns);
                s.append(")");
            }
            s.append(" as ");
            match n.materialized {
                Some(true) => {
                    s.hooks.check_clause(Clause::MaterializedCte)?;
                    s.append("materialized ");
                }
                Some(false) => {
                    s.hooks.check_clause(Clause::MaterializedCte)?;
                    s.append("not materialized ");
                }
                None => {}
            }
            s.expression(&n.expression)
        })
    }

    fn set_operation(&mut self, node: &SetOperationNode) -> Result<()> {
        self.append(match node.operator {
            SetOperator::Union => "union ",
            SetOperator::Intersect => "intersect ",
            SetOperator::Except => "except ",
        });
        if node.all {
            match node.operator {
                SetOperator::Intersect => self.hooks.check_clause(Clause::IntersectAll)?,
                SetOperator::Except => self.hooks.check_clause(Clause::ExceptAll)?,
                SetOperator::Union => {}
            }
            self.append("all ");
        } else if self.hooks.set_operations_write_distinct() {
            self.append("distinct ");
        }
        if matches!(node.expression, ExpressionNode::Parens(_)) {
            self.hooks.check_clause(Clause::ParenthesizedSetOperand)?;
        }
        // A query on the right of a set operation takes no parentheses of its own.
        self.parent = Parent::Parens;
        self.expression(&node.expression)
    }

    fn from(&mut self, node: &FromNode) -> Result<()> {
        self.append("from ");
        self.list(&node.froms, ", ", |s, n| s.expression(n))
    }

    fn where_(&mut self, node: &WhereNode) -> Result<()> {
        self.append("where ");
        self.expression(&node.where_)
    }

    /// `returning`, or T-SQL's `output` when the dialect asks for it: then each column takes
    /// `prefix` (`inserted.` or `deleted.`) in place of its table.
    fn returning(&mut self, node: &ReturningNode, prefix: &str) -> Result<()> {
        if !self.hooks.returning_as_output() {
            self.append("returning ");
            return self.list(&node.selections, ", ", |s, n| s.selection(n));
        }
        self.append("output ");
        self.list(&node.selections, ", ", |s, n| s.output_selection(n, prefix))
    }

    fn output_selection(&mut self, node: &SelectionNode, prefix: &str) -> Result<()> {
        match &node.selection {
            SelectionNodeChild::Reference(n) => {
                self.output_reference(&n.column, prefix);
                Ok(())
            }
            SelectionNodeChild::Column(n) => {
                self.append(prefix);
                self.identifier(&n.column);
                Ok(())
            }
            SelectionNodeChild::Alias(n) => {
                match &*n.node {
                    ExpressionNode::Reference(r) => self.output_reference(&r.column, prefix),
                    ExpressionNode::Column(c) => {
                        self.append(prefix);
                        self.identifier(&c.column);
                    }
                    other => self.expression(other)?,
                }
                self.append(" as ");
                self.identifier(&n.alias);
                Ok(())
            }
            SelectionNodeChild::SelectAll(_) => {
                self.append(prefix);
                self.append("*");
                Ok(())
            }
        }
    }

    fn output_reference(&mut self, column: &ReferenceColumn, prefix: &str) {
        self.append(prefix);
        match column {
            ReferenceColumn::Column(n) => self.identifier(&n.column),
            ReferenceColumn::SelectAll(_) => self.append("*"),
        }
    }

    fn join(&mut self, node: &JoinNode) -> Result<()> {
        if matches!(
            node.join_type,
            JoinType::LateralInnerJoin | JoinType::LateralLeftJoin | JoinType::LateralCrossJoin
        ) {
            self.hooks.check_clause(Clause::LateralJoin)?;
        }
        self.append(match node.join_type {
            JoinType::InnerJoin => "inner join",
            JoinType::LeftJoin => "left join",
            JoinType::RightJoin => "right join",
            JoinType::FullJoin => {
                self.hooks.check_clause(Clause::FullJoin)?;
                "full join"
            }
            JoinType::CrossJoin => "cross join",
            JoinType::LateralInnerJoin => "inner join lateral",
            JoinType::LateralLeftJoin => "left join lateral",
            JoinType::LateralCrossJoin => "cross join lateral",
            JoinType::Using => "using",
        });
        self.append(" ");
        self.expression(&node.table)?;
        if let Some(on) = &node.on {
            self.append(" on ");
            self.expression(&on.on)?;
        }
        Ok(())
    }

    fn order_by_item(&mut self, node: &OrderByItemNode) -> Result<()> {
        self.expression(&node.order_by)?;
        if let Some(direction) = &node.direction {
            self.append(" ");
            self.raw(direction)?;
        }
        Ok(())
    }

    fn selection(&mut self, node: &SelectionNode) -> Result<()> {
        match &node.selection {
            SelectionNodeChild::Reference(n) => self.reference(n),
            SelectionNodeChild::Column(n) => {
                self.identifier(&n.column);
                Ok(())
            }
            SelectionNodeChild::Alias(n) => self.alias(n),
            SelectionNodeChild::SelectAll(_) => {
                self.append("*");
                Ok(())
            }
        }
    }

    fn alias(&mut self, node: &AliasNode) -> Result<()> {
        self.expression(&node.node)?;
        self.append(" as ");
        self.identifier(&node.alias);
        Ok(())
    }

    fn reference(&mut self, node: &ReferenceNode) -> Result<()> {
        if let Some(table) = &node.table {
            let bare = self.bare_table.as_ref().is_some_and(|target| {
                target.identifier == table.table.identifier
                    && (table.table.schema.is_none() || table.table.schema == target.schema)
            });
            if !bare {
                self.table(table);
                self.append(".");
            }
        }
        match &node.column {
            ReferenceColumn::Column(n) => self.identifier(&n.column),
            ReferenceColumn::SelectAll(_) => self.append("*"),
        }
        Ok(())
    }

    fn json_reference(&mut self, node: &JsonReferenceNode) -> Result<()> {
        let parenthesize = self.hooks.parenthesize_json_reference();
        if parenthesize {
            self.append("(");
        }
        self.reference(&node.reference)?;
        match &node.traversal {
            JsonTraversal::Path(path) => {
                self.hooks.check_clause(Clause::JsonPath)?;
                if let Some(operator) = &path.in_operator {
                    self.operator(operator)?;
                }
                self.append("'$");
                for leg in &path.path_legs {
                    match leg.kind {
                        JsonPathLegKind::ArrayLocation => {
                            if !is_json_array_location(&leg.value) {
                                return Err(Error::InvalidJsonArrayLocation {
                                    value: leg.value.clone(),
                                });
                            }
                            self.append("[");
                            let value = self.hooks.sanitize_string_literal(&leg.value);
                            self.append(&value);
                            self.append("]");
                        }
                        JsonPathLegKind::Member => {
                            self.append(".\"");
                            let value = self.hooks.sanitize_json_path_member(&leg.value);
                            self.append(&value);
                            self.append("\"");
                        }
                    }
                }
                self.append("'");
            }
            JsonTraversal::OperatorChain(chain) => {
                self.hooks.check_clause(Clause::JsonOperatorChain)?;
                for (i, value) in chain.values.iter().enumerate() {
                    if i + 1 == chain.values.len() {
                        self.operator(&chain.operator)?;
                    } else {
                        self.append("->");
                    }
                    self.value(value)?;
                }
            }
        }
        if parenthesize {
            self.append(")");
        }
        Ok(())
    }

    fn table(&mut self, node: &TableNode) {
        if let Some(schema) = &node.table.schema {
            self.identifier(schema);
            self.append(".");
        }
        self.identifier(&node.table.identifier);
    }

    fn identifier(&mut self, node: &IdentifierNode) {
        let hooks = self.hooks;
        self.sql.push_str(hooks.get_left_identifier_wrapper());
        let name = hooks.sanitize_identifier(&node.name);
        self.sql.push_str(&name);
        self.sql.push_str(hooks.get_right_identifier_wrapper());
    }

    fn value(&mut self, node: &ValueNode) -> Result<()> {
        if node.immediate {
            self.hooks.append_immediate_value(&mut self.sql, &node.value)
        } else {
            self.append_value(&node.value);
            Ok(())
        }
    }

    fn primitive_value_list(&mut self, node: &PrimitiveValueListNode) {
        self.append("(");
        for (i, value) in node.values.iter().enumerate() {
            if i > 0 {
                self.append(", ");
            }
            self.append_value(value);
        }
        self.append(")");
    }

    fn raw(&mut self, node: &RawNode) -> Result<()> {
        for (i, fragment) in node.sql_fragments().iter().enumerate() {
            self.append(fragment);
            if let Some(parameter) = node.parameters().get(i) {
                self.parent = Parent::Raw;
                self.expression(parameter)?;
            }
        }
        Ok(())
    }

    fn operator(&mut self, node: &OperatorNode) -> Result<()> {
        match &node.operator {
            Op::Custom(raw) => self.raw(raw),
            op => {
                if *op == Op::BetweenSymmetric {
                    self.hooks.check_clause(Clause::BetweenSymmetric)?;
                }
                self.append(op.as_str().unwrap_or_default());
                Ok(())
            }
        }
    }

    fn binary_operation(&mut self, node: &BinaryOperationNode) -> Result<()> {
        // The node keeps what the caller wrote; the rewrite happens only in the output.
        // `x in ()` is invalid SQL on Postgres and `x = null` is never true.
        let empty_list = match &*node.right_operand {
            ExpressionNode::ValueList(n) => n.values.is_empty(),
            ExpressionNode::PrimitiveValueList(n) => n.values.is_empty(),
            _ => false,
        };
        match &node.operator.operator {
            Op::In if empty_list => {
                self.append("1 = 0");
                return Ok(());
            }
            Op::NotIn if empty_list => {
                self.append("1 = 1");
                return Ok(());
            }
            _ => {}
        }
        if matches!(&*node.right_operand, ExpressionNode::Value(v) if v.value == Value::Null) {
            let null_test = match &node.operator.operator {
                Op::Eq | Op::DoubleEq => Some(" is null"),
                Op::NotEq | Op::LtGt => Some(" is not null"),
                _ => None,
            };
            if let Some(null_test) = null_test {
                self.expression(&node.left_operand)?;
                self.append(null_test);
                return Ok(());
            }
        }
        self.expression(&node.left_operand)?;
        self.append(" ");
        self.operator(&node.operator)?;
        self.append(" ");
        self.expression(&node.right_operand)
    }

    fn unary_operation(&mut self, node: &UnaryOperationNode) -> Result<()> {
        self.operator(&node.operator)?;
        if node.operator.operator != Op::Minus {
            self.append(" ");
            return self.expression(&node.operand);
        }
        // `-` over text that starts with `-` (the immediate `-1`) would otherwise write `--`, a
        // line comment that swallows the rest of the statement.
        let start = self.sql.len();
        self.expression(&node.operand)?;
        if self.sql[start..].starts_with('-') {
            self.sql.insert(start, ' ');
        }
        Ok(())
    }
}

fn schemable_name(node: &SchemableIdentifierNode) -> String {
    match &node.schema {
        Some(schema) => format!("{}.{}", schema.name, node.identifier.name),
        None => node.identifier.name.clone(),
    }
}

/// The table name of a `from` entry or an update target, for an error message.
fn table_name(node: &ExpressionNode) -> String {
    match node {
        ExpressionNode::Table(t) => schemable_name(&t.table),
        ExpressionNode::Alias(a) => table_name(&a.node),
        _ => String::new(),
    }
}

/// An integer (`0`, `-1`) or SQLite's from-end form (`#-1`).
fn is_json_array_location(value: &str) -> bool {
    let digits = if let Some(rest) = value.strip_prefix("#-") {
        rest
    } else {
        value.strip_prefix('-').unwrap_or(value)
    };
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// `name` or `schema.name`, each part letters, digits, and underscores, not starting with a digit.
fn is_function_name(name: &str) -> bool {
    let part = |part: &str| {
        let mut chars = part.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    match name.split_once('.') {
        Some((schema, function)) => part(schema) && part(function),
        None => part(name),
    }
}
