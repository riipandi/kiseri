//! Reads SQL Server's catalog views (`sys.objects`, `sys.columns`, `sys.types`, and the schemas),
//! which carry what `information_schema` leaves out: identity columns, the type's own name, and
//! the `MS_Description` comment.

use kiseri::driver::BoxFuture;
use kiseri::introspection::{
    ColumnMetadata, DatabaseIntrospector, DatabaseMetadataOptions, SchemaMetadata, TableMetadata, query,
};
use kiseri::migration::DEFAULT_MIGRATION_TABLE;
use kiseri::sql::AssertSqlSafe;
use kiseri::{Error, QueryCreator, Result, Row, Value};

/// Reads the tables, views, and columns of the current database. The system schemas (`sys`,
/// `INFORMATION_SCHEMA`, `guest`, and the fixed `db_` roles) and the objects SQL Server ships are
/// left out. An identity column reads as auto-incrementing with no default value, which `sys.columns`
/// reports apart from a default constraint. A column's type is its name without a length
/// (`nvarchar`, `int`), and its type schema is `sys` for a built-in type.
///
/// Since v0.7.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct MssqlIntrospector;

const SCHEMAS_SQL: &str = "select s.name as [name] from sys.schemas as s \
    where s.name not in (N'sys', N'INFORMATION_SCHEMA', N'guest') and s.name not like N'db[_]%' \
    order by s.name";

macro_rules! tables_sql {
    ($exclude:literal) => {
        concat!(
            "select s.name as [schema], o.name as [table], ",
            "case when o.type = 'V' then 'view' else 'table' end as table_type, ",
            "c.name as [column], c.is_nullable as is_nullable, c.is_identity as is_identity, ",
            "cast(case when c.default_object_id <> 0 then 1 else 0 end as bit) as has_default, ",
            "t.name as [type], ts.name as type_schema, ",
            "cast(ep.value as nvarchar(max)) as column_description ",
            "from sys.objects as o ",
            "inner join sys.schemas as s on s.schema_id = o.schema_id ",
            "inner join sys.columns as c on c.object_id = o.object_id ",
            "inner join sys.types as t on t.user_type_id = c.user_type_id ",
            "inner join sys.schemas as ts on ts.schema_id = t.schema_id ",
            "left join sys.extended_properties as ep on ep.class = 1 and ep.major_id = c.object_id ",
            "and ep.minor_id = c.column_id and ep.name = N'MS_Description' ",
            "where o.type in ('U', 'V') and o.is_ms_shipped = 0 ",
            "and s.name not in (N'sys', N'INFORMATION_SCHEMA', N'guest') and s.name not like N'db[_]%'",
            $exclude,
            " order by s.name, o.name, c.column_id",
        )
    };
}

/// The table `get_tables` leaves out: a bare name in every schema, or a name in one schema. The
/// server compares the names by the database's collation, as it does when it looks the table up.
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
            Some(Self { schema: None, name }) => (tables_sql!(" and o.name <> @P1"), vec![Value::from(name.as_str())]),
            Some(Self {
                schema: Some(schema),
                name,
            }) => (
                tables_sql!(" and not (o.name = @P1 and s.name = @P2)"),
                vec![Value::from(name.as_str()), Value::from(schema.as_str())],
            ),
        }
    }
}

fn column(row: &Row) -> Result<ColumnMetadata> {
    Ok(ColumnMetadata {
        name: row.get("column")?,
        data_type: row.get("type")?,
        data_type_schema: row.get("type_schema")?,
        is_auto_incrementing: row.get("is_identity")?,
        is_nullable: row.get("is_nullable")?,
        has_default_value: row.get("has_default")?,
        comment: row.get::<Option<String>>("column_description")?,
    })
}

impl DatabaseIntrospector for MssqlIntrospector {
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
    fn the_migration_table_is_hidden_by_a_bound_name() {
        let hidden = Hidden::new(&options(None, false)).unwrap();
        let (sql, parameters) = Hidden::filter(hidden.as_ref());
        assert!(sql.contains("and o.name <> @P1 order by"));
        assert_eq!(parameters, [Value::from("kiseri_migration")]);

        let hidden = Hidden::new(&options(Some("hogwarts.Owl_Post"), false)).unwrap();
        let (sql, parameters) = Hidden::filter(hidden.as_ref());
        assert!(sql.contains("and not (o.name = @P1 and s.name = @P2) order by"));
        assert_eq!(parameters, [Value::from("Owl_Post"), Value::from("hogwarts")]);
    }

    #[test]
    fn internal_tables_leave_the_filter_off_and_a_bad_reference_fails() {
        let hidden = Hidden::new(&options(None, true)).unwrap();
        let (sql, parameters) = Hidden::filter(hidden.as_ref());
        assert!(!sql.contains("@P1"));
        assert!(parameters.is_empty());
        assert!(Hidden::new(&options(Some("a.b.c"), false)).is_err());
        assert!(Hidden::new(&options(Some(""), false)).is_err());
    }
}
