//! Mirrors Kysely's `dialect/postgres/postgres-introspector.ts`.

use crate::driver::BoxFuture;
use crate::introspection::{
    ColumnMetadata, DatabaseIntrospector, DatabaseMetadataOptions, SchemaMetadata, TableMetadata, query,
};
use crate::migration::DEFAULT_MIGRATION_TABLE;
use crate::query_creator::QueryCreator;
use crate::sql::AssertSqlSafe;
use crate::{Result, Row, Value};

/// Reads Postgres's `pg_catalog`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct PostgresIntrospector;

const SCHEMAS_SQL: &str = "select nspname::text as nspname from pg_catalog.pg_namespace";

// The text casts keep the `name` and `"char"` catalog types out of the row decoder.
//
// Two lookups differ from Kysely's query so the result stays consistent while another session
// drops a schema: the privilege check takes the schema's oid (by name it fails with "schema does
// not exist", by oid it returns null, which the filter drops), and a column is auto-incrementing
// when a sequence depends on it, the dependency `pg_get_serial_sequence` follows after it has
// resolved the table by name, which fails the same way.
macro_rules! tables_sql {
    ($exclude:literal) => {
        concat!(
            r#"select a.attname::text as "column", a.attnotnull as not_null, a.atthasdef as has_default, "#,
            r#"c.relname::text as "table", c.relkind::text as table_type, ns.nspname::text as "schema", "#,
            r#"typ.typname::text as "type", dtns.nspname::text as type_schema, "#,
            "col_description(a.attrelid, a.attnum) as column_description, ",
            "exists (select 1 from pg_catalog.pg_depend as d ",
            "inner join pg_catalog.pg_class as seq on seq.oid = d.objid ",
            "where d.classid = 'pg_catalog.pg_class'::regclass and d.refclassid = 'pg_catalog.pg_class'::regclass ",
            "and d.refobjid = a.attrelid and d.refobjsubid = a.attnum and d.deptype in ('a', 'i') ",
            "and seq.relkind = 'S') as auto_incrementing ",
            "from pg_catalog.pg_attribute as a ",
            "inner join pg_catalog.pg_class as c on a.attrelid = c.oid ",
            "inner join pg_catalog.pg_namespace as ns on c.relnamespace = ns.oid ",
            "inner join pg_catalog.pg_type as typ on a.atttypid = typ.oid ",
            "inner join pg_catalog.pg_namespace as dtns on typ.typnamespace = dtns.oid ",
            "where c.relkind in ('r', 'v', 'p', 'f') ",
            "and ns.nspname !~ '^pg_' and ns.nspname != 'information_schema' and ns.nspname != 'crdb_internal' ",
            "and has_schema_privilege(ns.oid, 'USAGE') ",
            "and a.attnum >= 0 and a.attisdropped != true",
            $exclude,
            " order by ns.nspname, c.relname, a.attnum",
        )
    };
}

fn tables_sql(options: DatabaseMetadataOptions) -> &'static str {
    if options.with_internal_tables {
        tables_sql!("")
    } else {
        tables_sql!(" and c.relname::text != $1")
    }
}

fn column(row: &Row) -> Result<ColumnMetadata> {
    Ok(ColumnMetadata {
        name: row.get("column")?,
        data_type: row.get("type")?,
        data_type_schema: Some(row.get("type_schema")?),
        is_auto_incrementing: row.get("auto_incrementing")?,
        is_nullable: !row.get::<bool>("not_null")?,
        has_default_value: row.get("has_default")?,
        comment: row.get("column_description")?,
    })
}

impl DatabaseIntrospector for PostgresIntrospector {
    fn get_schemas<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<Vec<SchemaMetadata>>> {
        Box::pin(async move {
            query(db, AssertSqlSafe(SCHEMAS_SQL), Vec::new())
                .await?
                .iter()
                .map(|row| {
                    Ok(SchemaMetadata {
                        name: row.get("nspname")?,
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
            let parameters = if options.with_internal_tables {
                Vec::new()
            } else {
                vec![Value::from(DEFAULT_MIGRATION_TABLE)]
            };
            let rows = query(db, AssertSqlSafe(tables_sql(options)), parameters).await?;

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
                        is_view: table_type == "v",
                        is_foreign: table_type == "f",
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
