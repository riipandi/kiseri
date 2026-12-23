//! Reads ClickHouse's `system` tables, which carry what `information_schema` leaves out (the
//! engine, and the type as ClickHouse writes it).

use kiseri::driver::BoxFuture;
use kiseri::introspection::{
    ColumnMetadata, DatabaseIntrospector, DatabaseMetadataOptions, SchemaMetadata, TableMetadata, query,
};
use kiseri::migration::DEFAULT_MIGRATION_TABLE;
use kiseri::sql::AssertSqlSafe;
use kiseri::{Error, QueryCreator, Result, Row, Value};

/// Reads `system.databases`, `system.tables`, and `system.columns`. A ClickHouse schema is a
/// database, so `get_schemas` lists the databases of the server, without its own, and `get_tables`
/// reads the current one. A data type is ClickHouse's full text, such as `Nullable(String)`. The
/// `.inner` tables that hold the rows of a materialized view and the migrator's lock are left out
/// like the migrator's table; `with_internal_tables` lists them.
///
/// Since v0.9.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClickhouseIntrospector;

const SCHEMAS_SQL: &str = "select name from system.databases \
    where name not in ('system', 'information_schema', 'INFORMATION_SCHEMA') order by name";

// A type accepts null when `Nullable` is outermost or inside `LowCardinality`; in `Array(Nullable(..))`
// it speaks of the elements.
macro_rules! tables_sql {
    ($exclude:literal) => {
        concat!(
            r#"select c.database as "schema", c.table as "table", "#,
            r#"toBool(endsWith(t.engine, 'View')) as is_view, c.name as "column", c.type as "type", "#,
            "toBool(match(c.type, '^(Nullable[(]|LowCardinality[(]Nullable[(]|Variant[(]|Dynamic)')) as is_nullable, ",
            "toBool(c.default_kind != '') as has_default, c.comment as column_comment ",
            "from system.columns as c ",
            "inner join system.tables as t on t.database = c.database and t.name = c.table ",
            "where c.database = currentDatabase()",
            $exclude,
            " order by c.table, c.position",
        )
    };
}

/// The table `get_tables` leaves out: a bare name in the current database, or a name in a database.
struct Hidden {
    schema: Option<String>,
    name: String,
}

impl Hidden {
    fn new(options: &DatabaseMetadataOptions) -> Result<Option<Self>> {
        if options.with_internal_tables {
            return Ok(None);
        }
        let reference = options.migration_table.as_deref().unwrap_or(DEFAULT_MIGRATION_TABLE);
        let parts: Vec<&str> = reference.split('.').map(str::trim).collect();
        let (schema, name) = match parts[..] {
            [name] if !name.is_empty() => (None, name),
            [schema, name] if !schema.is_empty() && !name.is_empty() => (Some(schema.to_owned()), name),
            _ => {
                return Err(Error::InvalidReference {
                    reference: reference.to_owned(),
                });
            }
        };
        Ok(Some(Self {
            schema,
            name: name.to_owned(),
        }))
    }

    /// The statement and its parameters; the names are bound, never put in the text.
    fn filter(this: Option<&Self>) -> (&'static str, Vec<Value>) {
        match this {
            None => (tables_sql!(""), Vec::new()),
            Some(Self { schema: None, name }) => (
                tables_sql!(
                    " and not startsWith(c.table, '.inner') and c.table != 'kiseri_migration_lock' and c.table != {p1:String}"
                ),
                vec![Value::from(name.as_str())],
            ),
            Some(Self {
                schema: Some(schema),
                name,
            }) => (
                tables_sql!(
                    " and not startsWith(c.table, '.inner') and c.table != 'kiseri_migration_lock' and not (c.table = {p1:String} and c.database = {p2:String})"
                ),
                vec![Value::from(name.as_str()), Value::from(schema.as_str())],
            ),
        }
    }
}

fn column(row: &Row) -> Result<ColumnMetadata> {
    let comment: String = row.get("column_comment")?;
    Ok(ColumnMetadata {
        name: row.get("column")?,
        data_type: row.get("type")?,
        data_type_schema: None,
        is_auto_incrementing: false,
        is_nullable: row.get("is_nullable")?,
        has_default_value: row.get("has_default")?,
        comment: Some(comment).filter(|comment| !comment.is_empty()),
    })
}

impl DatabaseIntrospector for ClickhouseIntrospector {
    fn get_schemas<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<Vec<SchemaMetadata>>> {
        Box::pin(async move {
            query(db, AssertSqlSafe(SCHEMAS_SQL), Vec::new())
                .await?
                .iter()
                .map(|row| Ok(SchemaMetadata { name: row.get("name")? }))
                .collect()
        })
    }

    fn get_tables<'a>(
        &'a self,
        db: &'a QueryCreator,
        options: DatabaseMetadataOptions,
    ) -> BoxFuture<'a, Result<Vec<TableMetadata>>> {
        Box::pin(async move {
            let hidden = Hidden::new(&options)?;
            let (sql, parameters) = Hidden::filter(hidden.as_ref());
            let rows = query(db, AssertSqlSafe(sql), parameters).await?;

            // The rows come ordered by table and column, so one table's columns are adjacent.
            let mut tables: Vec<TableMetadata> = Vec::new();
            for row in &rows {
                let name: String = row.get("table")?;
                if tables.last().is_none_or(|table| table.name != name) {
                    tables.push(TableMetadata {
                        name,
                        schema: Some(row.get("schema")?),
                        is_view: row.get("is_view")?,
                        is_foreign: false,
                        columns: Vec::new(),
                    });
                }
                if let Some(table) = tables.last_mut() {
                    table.columns.push(column(row)?);
                }
            }
            Ok(tables)
        })
    }
}

#[cfg(test)]
mod tests {
    use kiseri::Value;
    use kiseri::introspection::DatabaseMetadataOptions;

    use super::Hidden;

    fn options(migration_table: Option<&str>, with_internal_tables: bool) -> DatabaseMetadataOptions {
        DatabaseMetadataOptions {
            with_internal_tables,
            migration_table: migration_table.map(str::to_owned),
        }
    }

    #[test]
    fn the_migration_table_is_hidden_by_a_bound_name() {
        let hidden = Hidden::new(&options(None, false)).unwrap();
        let (sql, parameters) = Hidden::filter(hidden.as_ref());
        assert!(sql.contains("and c.table != {p1:String} order by"));
        assert!(sql.contains(super::super::clickhouse_adapter::LOCK_TABLE));
        assert_eq!(parameters, [Value::from("kiseri_migration")]);

        let hidden = Hidden::new(&options(Some("hogwarts.owl_post"), false)).unwrap();
        let (sql, parameters) = Hidden::filter(hidden.as_ref());
        assert!(sql.contains("c.table = {p1:String} and c.database = {p2:String}"));
        assert_eq!(parameters, [Value::from("owl_post"), Value::from("hogwarts")]);
    }

    #[test]
    fn internal_tables_leave_the_filter_off_and_a_bad_reference_fails() {
        let hidden = Hidden::new(&options(None, true)).unwrap();
        let (sql, parameters) = Hidden::filter(hidden.as_ref());
        assert!(!sql.contains(".inner"));
        assert!(parameters.is_empty());
        assert!(Hidden::new(&options(Some("a.b.c"), false)).is_err());
        assert!(Hidden::new(&options(Some(""), false)).is_err());
    }
}
