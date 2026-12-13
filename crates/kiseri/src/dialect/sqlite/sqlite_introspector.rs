//! Mirrors Kysely's `dialect/sqlite/sqlite-introspector.ts`.

use std::collections::HashMap;

use crate::driver::BoxFuture;
use crate::introspection::{
    ColumnMetadata, DatabaseIntrospector, DatabaseMetadataOptions, MIGRATION_TABLE, SchemaMetadata, TableMetadata,
    query,
};
use crate::query_creator::QueryCreator;
use crate::{Result, Value};

/// Reads SQLite's `sqlite_master` and `pragma_table_info`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct SqliteIntrospector;

// `\_` keeps a table named `sqliteer` visible: only SQLite's own `sqlite_` tables are left out.
const TABLE_FILTER: &str = r"type in ('table', 'view') and name not like 'sqlite\_%' escape '\'";

fn tables_sql(options: DatabaseMetadataOptions) -> String {
    let exclude = if options.with_internal_tables {
        ""
    } else {
        " and name != ?"
    };
    format!("select name, sql, type from sqlite_master where {TABLE_FILTER}{exclude} order by name")
}

fn columns_sql(options: DatabaseMetadataOptions) -> String {
    let exclude = if options.with_internal_tables {
        ""
    } else {
        " and name != ?"
    };
    format!(
        concat!(
            "with table_list as (select name from sqlite_master where {filter}{exclude}) ",
            r#"select tl.name as "table", p.cid, p.name, p.type, p."notnull", p.dflt_value, p.pk "#,
            "from table_list as tl, pragma_table_info(tl.name) as p order by tl.name, p.cid",
        ),
        filter = TABLE_FILTER,
        exclude = exclude,
    )
}

fn parameters(options: DatabaseMetadataOptions) -> Vec<Value> {
    if options.with_internal_tables {
        Vec::new()
    } else {
        vec![Value::from(MIGRATION_TABLE)]
    }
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
            let tables = query(db, &tables_sql(options), parameters(options)).await?;
            let rows = query(db, &columns_sql(options), parameters(options)).await?;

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
    use super::find_autoincrement;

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
