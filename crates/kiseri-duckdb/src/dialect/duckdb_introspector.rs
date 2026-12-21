//! Reads DuckDB's catalog functions, which carry what `information_schema` leaves out (a column's
//! default as text, the comment, internal objects) and report nullability as a boolean.

use kiseri::driver::BoxFuture;
use kiseri::introspection::{
    ColumnMetadata, DatabaseIntrospector, DatabaseMetadataOptions, SchemaMetadata, TableMetadata, query,
};
use kiseri::migration::DEFAULT_MIGRATION_TABLE;
use kiseri::sql::AssertSqlSafe;
use kiseri::{Error, QueryCreator, Result, Row, Value};

/// Reads `duckdb_columns()`, `duckdb_tables()`, `duckdb_views()`, and `duckdb_schemas()` of the
/// current database. A column whose default is `nextval(..)` reads as auto-incrementing and has no
/// default value, since DuckDB has no auto-increment keyword and a key takes its values from a
/// sequence.
///
/// Since v0.6.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct DuckdbIntrospector;

// `main` is flagged internal, so the filter keeps it by name. The attached `system` and `temp`
// databases are left out by `current_database()`.
const SCHEMAS_SQL: &str = "select schema_name from duckdb_schemas() \
    where database_name = current_database() and (schema_name = 'main' or not internal) \
    order by schema_name";

macro_rules! tables_sql {
    ($exclude:literal) => {
        concat!(
            r#"select c.schema_name as "schema", c.table_name as "table", t.table_type, "#,
            r#"c.column_name as "column", c.is_nullable, c.column_default is not null as has_default, "#,
            r#"coalesce(regexp_matches(c.column_default, '^nextval\('), false) as auto_incrementing, "#,
            r#"c.data_type as "type", c.comment as column_description "#,
            "from duckdb_columns() as c ",
            "inner join (select database_name, schema_name, table_name, 'table' as table_type from duckdb_tables() ",
            "union all select database_name, schema_name, view_name, 'view' from duckdb_views()) as t ",
            "on t.database_name = c.database_name and t.schema_name = c.schema_name and t.table_name = c.table_name ",
            "where c.database_name = current_database() and not c.internal",
            $exclude,
            " order by c.schema_name, c.table_name, c.column_index",
        )
    };
}

/// The table `get_tables` leaves out: a bare name in every schema, or a name in one schema. DuckDB
/// compares names without regard to case, so the filter does too.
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
                tables_sql!(" and lower(c.table_name) != lower($1)"),
                vec![Value::from(name.as_str())],
            ),
            Some(Self {
                schema: Some(schema),
                name,
            }) => (
                tables_sql!(" and not (lower(c.table_name) = lower($1) and lower(c.schema_name) = lower($2))"),
                vec![Value::from(name.as_str()), Value::from(schema.as_str())],
            ),
        }
    }
}

fn column(row: &Row) -> Result<ColumnMetadata> {
    let auto_incrementing: bool = row.get("auto_incrementing")?;
    Ok(ColumnMetadata {
        name: row.get("column")?,
        data_type: row.get("type")?,
        data_type_schema: None,
        is_auto_incrementing: auto_incrementing,
        is_nullable: row.get("is_nullable")?,
        has_default_value: !auto_incrementing && row.get::<bool>("has_default")?,
        comment: row.get("column_description")?,
    })
}

impl DatabaseIntrospector for DuckdbIntrospector {
    fn get_schemas<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<Vec<SchemaMetadata>>> {
        Box::pin(async move {
            query(db, AssertSqlSafe(SCHEMAS_SQL), Vec::new())
                .await?
                .iter()
                .map(|row| {
                    Ok(SchemaMetadata {
                        name: row.get("schema_name")?,
                    })
                })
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

            // The rows come ordered by schema, table, and column, so one table's columns are
            // adjacent.
            let mut tables: Vec<TableMetadata> = Vec::new();
            for row in &rows {
                let name: String = row.get("table")?;
                let schema: String = row.get("schema")?;
                let is_new = tables
                    .last()
                    .is_none_or(|table| table.name != name || table.schema.as_deref() != Some(&schema));
                if is_new {
                    let table_type: String = row.get("table_type")?;
                    tables.push(TableMetadata {
                        name,
                        schema: Some(schema),
                        is_view: table_type == "view",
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
    fn the_migration_table_is_hidden_by_a_bound_name_without_regard_to_case() {
        let hidden = Hidden::new(&options(None, false)).unwrap();
        let (sql, parameters) = Hidden::filter(hidden.as_ref());
        assert!(sql.contains("and lower(c.table_name) != lower($1) order by"));
        assert_eq!(parameters, [Value::from("kiseri_migration")]);

        let hidden = Hidden::new(&options(Some("hogwarts.Owl_Post"), false)).unwrap();
        let (sql, parameters) = Hidden::filter(hidden.as_ref());
        assert!(sql.contains("lower(c.table_name) = lower($1) and lower(c.schema_name) = lower($2)"));
        assert_eq!(parameters, [Value::from("Owl_Post"), Value::from("hogwarts")]);
    }

    #[test]
    fn internal_tables_leave_the_filter_off_and_a_bad_reference_fails() {
        let hidden = Hidden::new(&options(None, true)).unwrap();
        let (sql, parameters) = Hidden::filter(hidden.as_ref());
        assert!(!sql.contains("lower("));
        assert!(parameters.is_empty());
        assert!(Hidden::new(&options(Some("a.b.c"), false)).is_err());
        assert!(Hidden::new(&options(Some(""), false)).is_err());
    }
}
