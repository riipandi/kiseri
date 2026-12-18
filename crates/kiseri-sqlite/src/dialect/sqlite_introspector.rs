//! Mirrors Kysely's `sqlite-introspector.ts`.

use std::collections::HashMap;

use kiseri::driver::BoxFuture;
use kiseri::introspection::{
    ColumnMetadata, DatabaseIntrospector, DatabaseMetadataOptions, SchemaMetadata, TableMetadata, query,
};
use kiseri::migration::DEFAULT_MIGRATION_TABLE;
use kiseri::sql::AssertSqlSafe;
use kiseri::{Error, QueryCreator, Result, Value};

/// Reads SQLite's `sqlite_master` and `pragma_table_info`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct SqliteIntrospector;

/// The table the libSQL adapter keeps its migration lock row in.
const MIGRATION_LOCK_TABLE: &str = "kiseri_migration_lock";

// `\_` keeps a table named `sqliteer` visible: only SQLite's own `sqlite_` tables are left out, and
// Turso's `__turso_internal_` tables, which a SQLite database never has.
macro_rules! table_filter {
    () => {
        r"type in ('table', 'view') and name not like 'sqlite\_%' escape '\' and name not like '\_\_turso\_internal\_%' escape '\'"
    };
}

macro_rules! tables_sql {
    ($exclude:literal) => {
        concat!(
            "select name, sql, type from sqlite_master where ",
            table_filter!(),
            $exclude,
            " order by name"
        )
    };
}

macro_rules! columns_sql {
    ($exclude:literal) => {
        concat!(
            "with table_list as (select name from sqlite_master where ",
            table_filter!(),
            $exclude,
            ") ",
            r#"select tl.name as "table", p.cid, p.name, p.type, p."notnull", p.dflt_value, p.pk "#,
            "from table_list as tl, pragma_table_info(tl.name) as p order by tl.name, p.cid",
        )
    };
}

fn tables_sql(hidden: &[String]) -> &'static str {
    match hidden.len() {
        0 => tables_sql!(""),
        1 => tables_sql!(" and name != ?"),
        _ => tables_sql!(" and name not in (?, ?)"),
    }
}

fn columns_sql(hidden: &[String]) -> &'static str {
    match hidden.len() {
        0 => columns_sql!(""),
        1 => columns_sql!(" and name != ?"),
        _ => columns_sql!(" and name not in (?, ?)"),
    }
}

/// The tables `get_tables` leaves out: the migration table and the lock table. `main` is the only
/// schema read, so a migration table qualified with any other schema hides nothing; the names are
/// bound, never put in the statement.
fn hidden_tables(options: &DatabaseMetadataOptions) -> Result<Vec<String>> {
    if options.with_internal_tables {
        return Ok(Vec::new());
    }
    let reference = options.migration_table.as_deref().unwrap_or(DEFAULT_MIGRATION_TABLE);
    let parts: Vec<&str> = reference.split('.').map(str::trim).collect();
    let migration = match parts[..] {
        [name] if !name.is_empty() => Some(name.to_owned()),
        [schema, name] if !schema.is_empty() && !name.is_empty() => {
            schema.eq_ignore_ascii_case("main").then(|| name.to_owned())
        }
        _ => {
            return Err(Error::InvalidReference {
                reference: reference.to_owned(),
            });
        }
    };
    Ok(migration.into_iter().chain([MIGRATION_LOCK_TABLE.to_owned()]).collect())
}

struct Column {
    name: String,
    data_type: String,
    not_null: bool,
    has_default: bool,
    pk: i64,
}

/// SQLite keeps no flag for `autoincrement`, so the column is the one whose definition in the
/// stored `create` statement holds the word.
fn find_autoincrement(create_sql: Option<&str>) -> Option<String> {
    let part = create_sql?
        .split(['(', ')', ','])
        .find(|part| part.to_lowercase().contains("autoincrement"))?;
    let name = part.split_whitespace().next()?;
    Some(name.replace(['"', '`'], ""))
}

impl DatabaseIntrospector for SqliteIntrospector {
    fn get_schemas<'a>(&'a self, _db: &'a QueryCreator) -> BoxFuture<'a, Result<Vec<SchemaMetadata>>> {
        // SQLite has no schemas.
        Box::pin(async { Ok(Vec::new()) })
    }

    fn get_tables<'a>(
        &'a self,
        db: &'a QueryCreator,
        options: DatabaseMetadataOptions,
    ) -> BoxFuture<'a, Result<Vec<TableMetadata>>> {
        Box::pin(async move {
            let hidden = hidden_tables(&options)?;
            let parameters = || hidden.iter().map(|name| Value::from(name.as_str())).collect();
            let tables = query(db, AssertSqlSafe(tables_sql(&hidden)), parameters()).await?;
            let rows = query(db, AssertSqlSafe(columns_sql(&hidden)), parameters()).await?;

            let mut columns_by_table: HashMap<String, Vec<Column>> = HashMap::new();
            for row in &rows {
                columns_by_table.entry(row.get("table")?).or_default().push(Column {
                    name: row.get("name")?,
                    data_type: row.get("type")?,
                    not_null: row.get("notnull")?,
                    has_default: row.get::<Option<String>>("dflt_value")?.is_some(),
                    pk: row.get("pk")?,
                });
            }

            tables
                .iter()
                .map(|row| {
                    let name: String = row.get("name")?;
                    let columns = columns_by_table.remove(&name).unwrap_or_default();
                    let mut auto_increment = find_autoincrement(row.get::<Option<String>>("sql")?.as_deref());
                    if auto_increment.is_none() {
                        // A lone `integer primary key` is the rowid alias, which fills itself in.
                        // https://www.sqlite.org/autoinc.html
                        let mut keys = columns.iter().filter(|column| column.pk > 0);
                        if let (Some(key), None) = (keys.next(), keys.next())
                            && key.data_type.eq_ignore_ascii_case("integer")
                        {
                            auto_increment = Some(key.name.clone());
                        }
                    }
                    Ok(TableMetadata {
                        is_view: row.get::<String>("type")? == "view",
                        is_foreign: false,
                        schema: None,
                        columns: columns
                            .into_iter()
                            .map(|column| ColumnMetadata {
                                is_auto_incrementing: auto_increment.as_deref() == Some(&column.name),
                                is_nullable: !column.not_null,
                                has_default_value: column.has_default,
                                data_type: column.data_type,
                                data_type_schema: None,
                                comment: None,
                                name: column.name,
                            })
                            .collect(),
                        name,
                    })
                })
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{columns_sql, find_autoincrement, tables_sql};

    #[test]
    fn the_catalog_queries_leave_out_internal_tables() {
        let none: [String; 0] = [];
        let one = ["kiseri_migration".to_owned()];
        let two = ["kiseri_migration".to_owned(), "kiseri_migration_lock".to_owned()];
        let filter = r"type in ('table', 'view') and name not like 'sqlite\_%' escape '\' and name not like '\_\_turso\_internal\_%' escape '\'";
        assert_eq!(
            tables_sql(&none),
            format!("select name, sql, type from sqlite_master where {filter} order by name")
        );
        assert_eq!(
            tables_sql(&one),
            format!("select name, sql, type from sqlite_master where {filter} and name != ? order by name")
        );
        assert_eq!(
            tables_sql(&two),
            format!("select name, sql, type from sqlite_master where {filter} and name not in (?, ?) order by name")
        );
        assert_eq!(
            columns_sql(&two),
            format!(
                "with table_list as (select name from sqlite_master where {filter} and name not in (?, ?)) \
                 select tl.name as \"table\", p.cid, p.name, p.type, p.\"notnull\", p.dflt_value, p.pk \
                 from table_list as tl, pragma_table_info(tl.name) as p order by tl.name, p.cid"
            )
        );
    }

    #[test]
    fn finds_the_column_that_autoincrements() {
        let cases = [
            ("create table t (id integer primary key autoincrement, name text)", Some("id")),
            (r#"create table t ("id" integer primary key AUTOINCREMENT)"#, Some("id")),
            ("create table t (name text, `id` integer primary key autoincrement)", Some("id")),
            ("create table t (id integer primary key)", None),
            ("create table t (name text, note text default 'autoincrement')", Some("note")),
        ];
        for (sql, expected) in cases {
            assert_eq!(find_autoincrement(Some(sql)).as_deref(), expected, "{sql}");
        }
        assert_eq!(find_autoincrement(None), None);
    }
}
