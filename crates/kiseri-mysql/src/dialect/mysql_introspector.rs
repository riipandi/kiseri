//! Mirrors Kysely's `mysql-introspector.ts`.

use kiseri::driver::BoxFuture;
use kiseri::introspection::{
    ColumnMetadata, DatabaseIntrospector, DatabaseMetadataOptions, SchemaMetadata, TableMetadata, query,
};
use kiseri::migration::DEFAULT_MIGRATION_TABLE;
use kiseri::sql::AssertSqlSafe;
use kiseri::{Error, QueryCreator, Result, Row, Value};

use super::Flavor;

/// Reads MySQL's `information_schema`. A MySQL schema is a database, so `get_schemas` lists the
/// databases of the server and `get_tables` reads the current one.
///
/// Since v0.3.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct MysqlIntrospector {
    flavor: Flavor,
}

impl MysqlIntrospector {
    #[cfg(test)]
    pub(crate) fn for_flavor(flavor: Flavor) -> Self {
        Self { flavor }
    }
}

// MySQL 8 names the `information_schema` columns in upper case and MariaDB in lower case, and a
// row is read by its exact name, so each column is aliased. The text columns are cast to `char`
// so they come back as text and not as bytes, whatever the catalog's character set is.
const SCHEMAS_SQL: &str = "select cast(schema_name as char) as `name` from information_schema.schemata";

macro_rules! tables_sql {
    ($exclude:literal) => {
        concat!(
            "select cast(columns.column_name as char) as `column`, ",
            "cast(columns.column_default as char) as column_default, ",
            "cast(columns.table_name as char) as `table`, ",
            "cast(columns.table_schema as char) as `schema`, ",
            "cast(tables.table_type as char) as table_type, ",
            "cast(tables.engine as char) as engine, ",
            "cast(columns.is_nullable as char) as is_nullable, ",
            "cast(columns.data_type as char) as data_type, ",
            "cast(columns.extra as char) as extra, ",
            "cast(columns.column_comment as char) as column_comment ",
            "from information_schema.columns as columns ",
            "inner join information_schema.tables as tables ",
            "on columns.table_catalog = tables.table_catalog ",
            "and columns.table_schema = tables.table_schema ",
            "and columns.table_name = tables.table_name ",
            "where columns.table_schema = database()",
            $exclude,
            " order by columns.table_name, columns.ordinal_position",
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
            Some(Self { schema: None, name }) => {
                (tables_sql!(" and columns.table_name != ?"), vec![Value::from(name.as_str())])
            }
            Some(Self {
                schema: Some(schema),
                name,
            }) => (
                tables_sql!(" and not (columns.table_name = ? and columns.table_schema = ?)"),
                vec![Value::from(name.as_str()), Value::from(schema.as_str())],
            ),
        }
    }
}

impl MysqlIntrospector {
    fn column(&self, row: &Row) -> Result<ColumnMetadata> {
        let default: Option<String> = row.get("column_default")?;
        // MariaDB reports a nullable column with no default as the text `NULL`, where MySQL says
        // SQL `NULL`. An explicit default of that word is quoted, so the bare word is no default.
        let has_default_value = match default.as_deref() {
            None => false,
            Some("NULL") => self.flavor != Flavor::Mariadb,
            Some(_) => true,
        };
        let extra: String = row.get("extra")?;
        let nullable: String = row.get("is_nullable")?;
        let comment: Option<String> = row.get("column_comment")?;
        Ok(ColumnMetadata {
            name: row.get("column")?,
            data_type: row.get("data_type")?,
            data_type_schema: None,
            is_auto_incrementing: extra.contains("auto_increment"),
            is_nullable: nullable == "YES",
            has_default_value,
            comment: comment.filter(|comment| !comment.is_empty()),
        })
    }
}

impl DatabaseIntrospector for MysqlIntrospector {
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

            // The rows come ordered by table and column position, so one table's columns are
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
                    let engine: Option<String> = row.get("engine")?;
                    tables.push(TableMetadata {
                        name,
                        schema: Some(schema),
                        is_view: table_type == "VIEW",
                        is_foreign: engine.as_deref() == Some("FEDERATED"),
                        columns: Vec::new(),
                    });
                }
                if let Some(table) = tables.last_mut() {
                    table.columns.push(self.column(row)?);
                }
            }
            Ok(tables)
        })
    }
}

#[cfg(test)]
mod tests {
    use kiseri::Value;

    use super::*;
    use crate::test_driver::{Script, block_on, kiseri, row};

    const COLUMNS: [&str; 10] = [
        "column",
        "column_default",
        "table",
        "schema",
        "table_type",
        "engine",
        "is_nullable",
        "data_type",
        "extra",
        "column_comment",
    ];

    fn text(value: &str) -> Value {
        Value::Text(value.to_owned())
    }

    #[allow(clippy::too_many_arguments)]
    fn column_row(
        name: &str,
        default: Value,
        table: &str,
        table_type: &str,
        nullable: &str,
        extra: &str,
        comment: Value,
    ) -> kiseri::Row {
        row(
            &COLUMNS,
            vec![
                text(name),
                default,
                text(table),
                text("hogwarts"),
                text(table_type),
                text("InnoDB"),
                text(nullable),
                text("varchar"),
                text(extra),
                comment,
            ],
        )
    }

    fn tables(
        flavor: Flavor,
        rows: Vec<kiseri::Row>,
        options: DatabaseMetadataOptions,
    ) -> (Vec<TableMetadata>, Vec<(String, Vec<Value>)>) {
        let script = Script::new([rows]);
        let db = kiseri(flavor, &script);
        let tables = block_on(MysqlIntrospector::for_flavor(flavor).get_tables(&db, options)).unwrap();
        let executed = script.executed.lock().unwrap().clone();
        (tables, executed)
    }

    #[test]
    fn a_row_becomes_a_column_of_its_table() {
        let rows = vec![
            column_row("id", Value::Null, "wizard", "BASE TABLE", "NO", "auto_increment", text("")),
            column_row(
                "first_name",
                text("Harry"),
                "wizard",
                "BASE TABLE",
                "YES",
                "",
                text("given name"),
            ),
            column_row("id", Value::Null, "house_view", "VIEW", "NO", "", Value::Null),
        ];
        let (tables, _) = tables(Flavor::Mysql, rows, DatabaseMetadataOptions::default());
        assert_eq!(tables.len(), 2);
        let wizard = &tables[0];
        assert_eq!((wizard.name.as_str(), wizard.schema.as_deref()), ("wizard", Some("hogwarts")));
        assert!(!wizard.is_view && !wizard.is_foreign);
        let id = &wizard.columns[0];
        assert!(id.is_auto_incrementing && !id.is_nullable && !id.has_default_value);
        assert_eq!(id.comment, None);
        let first_name = &wizard.columns[1];
        assert!(first_name.is_nullable && first_name.has_default_value && !first_name.is_auto_incrementing);
        assert_eq!(first_name.comment.as_deref(), Some("given name"));
        assert!(tables[1].is_view);
    }

    #[test]
    fn a_default_that_reads_null_is_none_on_mariadb_and_a_default_on_mysql() {
        let rows = || {
            vec![column_row(
                "pet",
                text("NULL"),
                "wizard",
                "BASE TABLE",
                "YES",
                "",
                Value::Null,
            )]
        };
        let (mariadb, _) = tables(Flavor::Mariadb, rows(), DatabaseMetadataOptions::default());
        assert!(!mariadb[0].columns[0].has_default_value);
        let (mysql, _) = tables(Flavor::Mysql, rows(), DatabaseMetadataOptions::default());
        assert!(mysql[0].columns[0].has_default_value);
    }

    #[test]
    fn the_migration_table_is_left_out_by_a_bound_name() {
        let (_, executed) = tables(Flavor::Mysql, Vec::new(), DatabaseMetadataOptions::default());
        assert!(
            executed[0]
                .0
                .ends_with("and columns.table_name != ? order by columns.table_name, columns.ordinal_position")
        );
        assert_eq!(executed[0].1, [text(DEFAULT_MIGRATION_TABLE)]);

        let options = DatabaseMetadataOptions {
            migration_table: Some("hogwarts.log".to_owned()),
            ..DatabaseMetadataOptions::default()
        };
        let (_, executed) = tables(Flavor::Mysql, Vec::new(), options);
        assert!(
            executed[0]
                .0
                .contains("and not (columns.table_name = ? and columns.table_schema = ?)")
        );
        assert_eq!(executed[0].1, [text("log"), text("hogwarts")]);

        let options = DatabaseMetadataOptions {
            with_internal_tables: true,
            ..DatabaseMetadataOptions::default()
        };
        let (_, executed) = tables(Flavor::Mysql, Vec::new(), options);
        assert!(executed[0].1.is_empty());
        assert!(!executed[0].0.contains("table_name != ?"));
    }

    #[test]
    fn a_name_with_three_parts_is_refused_before_anything_runs() {
        let script = Script::new([]);
        let db = kiseri(Flavor::Mysql, &script);
        let options = DatabaseMetadataOptions {
            migration_table: Some("a.b.c".to_owned()),
            ..DatabaseMetadataOptions::default()
        };
        let error = block_on(MysqlIntrospector::default().get_tables(&db, options)).unwrap_err();
        assert!(matches!(error, Error::InvalidReference { .. }), "{error:?}");
        assert!(script.statements().is_empty());
    }

    #[test]
    fn schemas_are_read_by_a_lower_case_alias() {
        let script = Script::new([vec![row(&["name"], vec![text("hogwarts")])]]);
        let db = kiseri(Flavor::Mysql, &script);
        let schemas = block_on(MysqlIntrospector::default().get_schemas(&db)).unwrap();
        assert_eq!(
            schemas,
            [SchemaMetadata {
                name: "hogwarts".to_owned()
            }]
        );
        assert_eq!(script.statements(), [SCHEMAS_SQL]);
    }
}
