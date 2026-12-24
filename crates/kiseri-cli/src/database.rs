//! The `database:` commands and the table-dropping half of `migration:fresh`.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

use kiseri::introspection::{DatabaseMetadataOptions, TableMetadata};

use crate::cli::DatabaseCommand;
use crate::context::{Context, open_clickhouse, open_duckdb, open_mssql, open_mysql, open_postgres};
use crate::error::CliError;
use crate::guard;
use crate::migration::{self, Source};
use crate::session::{Engine, Session, identifier, statement, table, text, word};
use crate::url::{
    MysqlAddress, PostgresAddress, Target, clickhouse_maintenance_url, maintenance_url, mssql_maintenance_url,
    mysql_maintenance_url,
};

/// The database every Postgres server has, where `create database` and `drop database` run.
const MAINTENANCE_DATABASE: &str = "postgres";

/// The databases every MySQL server has for itself: `drop database` on one would break the server,
/// and Kiseri never creates them.
const MYSQL_SYSTEM_DATABASES: [&str; 4] = ["mysql", "information_schema", "performance_schema", "sys"];

/// The databases every SQL Server instance has for itself.
const MSSQL_SYSTEM_DATABASES: [&str; 4] = ["master", "model", "msdb", "tempdb"];

/// The databases a ClickHouse server has for itself, and `default`, which a connection that names no
/// database starts in.
const CLICKHOUSE_SYSTEM_DATABASES: [&str; 3] = ["default", "information_schema", "system"];

/// Ends each `drop` on ClickHouse. `sync` waits until the data is gone, so a replicated table can be
/// made again under the same path. The setting lets objects that depend on each other (a dictionary
/// and the table it reads) go in any order, since all of them go.
const CLICKHOUSE_DROP: &str = " sync settings check_table_dependencies = 0";

/// SQLite keeps these beside the database file.
const SQLITE_SIDE_FILES: [&str; 3] = ["-wal", "-shm", "-journal"];

/// Turso keeps the same, and a database in MVCC mode adds a `-log` file.
const TURSO_SIDE_FILES: [&str; 4] = ["-wal", "-shm", "-journal", "-log"];

/// DuckDB writes its write-ahead log to `<file>.wal`, and a process that ends before the engine
/// closes the file leaves it for the next open to replay.
const DUCKDB_SIDE_FILES: [&str; 1] = [".wal"];

pub(crate) async fn execute(command: &DatabaseCommand, context: &Context, source: &Source) -> Result<(), CliError> {
    match command {
        DatabaseCommand::Create => {
            let target = context.target()?;
            manageable(&target, "create")?;
            create(&target, context.config_dir()).await
        }
        DatabaseCommand::Drop { force } => {
            let target = context.target()?;
            manageable(&target, "drop")?;
            guard::confirm(&target, "drop the database", *force)?;
            drop_database(&target, context.config_dir()).await
        }
        DatabaseCommand::Reset { force } => {
            let target = context.target()?;
            manageable(&target, "reset")?;
            migration::refuse_a_pooler(context)?;
            guard::confirm(&target, "drop, create, and migrate the database", *force)?;
            drop_database(&target, context.config_dir()).await?;
            create(&target, context.config_dir()).await?;
            migration::migrate(context, source).await
        }
    }
}

/// Refuses, before anything asks or connects, a database the CLI cannot create or drop: a libSQL
/// server has no statement for it, and its databases belong to the server's own tools.
fn manageable(target: &Target, verb: &str) -> Result<(), CliError> {
    match target {
        Target::Libsql { .. } => Err(CliError::Invalid(format!(
            "cannot {verb} a libSQL database: a server makes and removes its databases itself (`turso db create` and `turso db destroy` on Turso Cloud, the namespace calls of the admin API on `sqld`)"
        ))),
        // A DuckDB file is made and read by the engine, so a build without it can do neither.
        #[cfg(not(feature = "duckdb"))]
        Target::DuckdbMemory | Target::DuckdbFile(_) => Err(crate::context::missing_driver("DuckDB", "duckdb")),
        _ => Ok(()),
    }
}

async fn create(target: &Target, base: &Path) -> Result<(), CliError> {
    match target {
        Target::SqliteMemory => Err(in_memory("sqlite", "create")),
        Target::TursoMemory => Err(in_memory("turso", "create")),
        Target::DuckdbMemory => Err(in_memory("duckdb", "create")),
        Target::SqliteFile(path) | Target::TursoFile(path) => create_file(path),
        Target::DuckdbFile(path) => create_duckdb_file(path),
        Target::Libsql { .. } => manageable(target, "create"),
        Target::Postgres(url) => {
            let name = database_name(url)?;
            let admin = open_postgres(&maintenance_url(url), base, false)?;
            admin
                .run(&statement("create database ", vec![identifier(&name)]))
                .await?;
            say(&format!("created database {name}"));
            Ok(())
        }
        Target::Mysql(url) => {
            let name = mysql_database_name(url)?;
            let admin = open_mysql(&mysql_maintenance_url(url), base)?;
            admin
                .run(&statement("create database ", vec![identifier(&name)]))
                .await?;
            say(&format!("created database {name}"));
            Ok(())
        }
        Target::Mssql(url) => {
            let name = mysql_database_name(url)?;
            let admin = open_mssql(&mssql_maintenance_url(url))?;
            admin
                .run(&statement("create database ", vec![identifier(&name)]))
                .await?;
            say(&format!("created database {name}"));
            Ok(())
        }
        Target::Clickhouse(url) => {
            let (name, admin) = clickhouse_admin(url)?;
            admin
                .run(&statement("create database ", vec![identifier(&name)]))
                .await?;
            say(&format!("created database {name}"));
            Ok(())
        }
    }
}

async fn drop_database(target: &Target, base: &Path) -> Result<(), CliError> {
    match target {
        Target::SqliteMemory => Err(in_memory("sqlite", "drop")),
        Target::TursoMemory => Err(in_memory("turso", "drop")),
        Target::DuckdbMemory => Err(in_memory("duckdb", "drop")),
        Target::SqliteFile(path) => drop_file(path, &SQLITE_SIDE_FILES, FileKind::Sqlite),
        Target::TursoFile(path) => drop_file(path, &TURSO_SIDE_FILES, FileKind::Sqlite),
        Target::DuckdbFile(path) => drop_file(path, &DUCKDB_SIDE_FILES, FileKind::Duckdb),
        Target::Libsql { .. } => manageable(target, "drop"),
        Target::Postgres(url) => {
            let name = database_name(url)?;
            if name == MAINTENANCE_DATABASE {
                return Err(CliError::Invalid(format!(
                    "refusing to drop `{MAINTENANCE_DATABASE}`: Kiseri connects to it to create and drop databases"
                )));
            }
            let admin = open_postgres(&maintenance_url(url), base, false)?;
            // The double cast makes the server truncate a name past 63 bytes, as `create database` did.
            let found = admin
                .run(&statement(
                    "select 1 from pg_database where datname = cast(cast(",
                    vec![text(&name), word(" as text) as name)")],
                ))
                .await?;
            if found.rows.is_empty() {
                say(&format!("nothing to drop: database {name} does not exist"));
                return Ok(());
            }
            // `if exists` stays: another session may drop the database after the check.
            admin
                .run(&statement("drop database if exists ", vec![identifier(&name)]))
                .await?;
            say(&format!("dropped database {name}"));
            Ok(())
        }
        Target::Mysql(url) => {
            let name = mysql_database_name(url)?;
            if MYSQL_SYSTEM_DATABASES
                .iter()
                .any(|system| name.eq_ignore_ascii_case(system))
            {
                return Err(CliError::Invalid(format!(
                    "refusing to drop `{name}`: it is one of the server's own databases"
                )));
            }
            let admin = open_mysql(&mysql_maintenance_url(url), base)?;
            let found = admin
                .run(&statement(
                    "select 1 from information_schema.schemata where schema_name = ",
                    vec![text(&name)],
                ))
                .await?;
            if found.rows.is_empty() {
                say(&format!("nothing to drop: database {name} does not exist"));
                return Ok(());
            }
            // `if exists` stays: another session may drop the database after the check.
            admin
                .run(&statement("drop database if exists ", vec![identifier(&name)]))
                .await?;
            say(&format!("dropped database {name}"));
            Ok(())
        }
        Target::Mssql(url) => {
            let name = mysql_database_name(url)?;
            if MSSQL_SYSTEM_DATABASES
                .iter()
                .any(|system| name.eq_ignore_ascii_case(system))
            {
                return Err(CliError::Invalid(format!(
                    "refusing to drop `{name}`: it is one of the server's own databases"
                )));
            }
            let admin = open_mssql(&mssql_maintenance_url(url))?;
            let found = admin
                .run(&statement("select 1 from sys.databases where name = ", vec![text(&name)]))
                .await?;
            if found.rows.is_empty() {
                say(&format!("nothing to drop: database {name} does not exist"));
                return Ok(());
            }
            // `drop database` waits for every session in the database; single-user mode rolls them
            // back and keeps a new one out.
            admin
                .run(&statement(
                    "alter database ",
                    vec![identifier(&name), word(" set single_user with rollback immediate")],
                ))
                .await?;
            // `if exists` stays: another session may drop the database after the check.
            admin
                .run(&statement("drop database if exists ", vec![identifier(&name)]))
                .await?;
            say(&format!("dropped database {name}"));
            Ok(())
        }
        Target::Clickhouse(url) => {
            let (name, admin) = clickhouse_admin(url)?;
            if CLICKHOUSE_SYSTEM_DATABASES
                .iter()
                .any(|system| name.eq_ignore_ascii_case(system))
            {
                return Err(CliError::Invalid(format!(
                    "refusing to drop `{name}`: it is one of the server's own databases"
                )));
            }
            let found = admin
                .run(&statement("select 1 from system.databases where name = ", vec![text(&name)]))
                .await?;
            if found.rows.is_empty() {
                say(&format!("nothing to drop: database {name} does not exist"));
                return Ok(());
            }
            // `if exists` stays: another session may drop the database after the check.
            admin
                .run(&statement("drop database if exists ", vec![identifier(&name), word(" sync")]))
                .await?;
            say(&format!("dropped database {name}"));
            Ok(())
        }
    }
}

/// The database a ClickHouse URL names, and a session on the `system` database of its server. The
/// driver reads the whole URL first, so one it refuses is refused here too, before its path is
/// replaced.
fn clickhouse_admin(url: &str) -> Result<(String, Session), CliError> {
    open_clickhouse(url)?;
    Ok((mysql_database_name(url)?, open_clickhouse(&clickhouse_maintenance_url(url))?))
}

fn database_name(url: &str) -> Result<String, CliError> {
    PostgresAddress::parse(url)
        .database
        .ok_or_else(|| CliError::Invalid("the database URL names no database".to_owned()))
}

fn mysql_database_name(url: &str) -> Result<String, CliError> {
    MysqlAddress::parse(url)
        .database
        .ok_or_else(|| CliError::Invalid("the database URL names no database".to_owned()))
}

fn in_memory(scheme: &str, verb: &str) -> CliError {
    CliError::Invalid(format!(
        "`{scheme}::memory:` exists only inside one running process, so there is no database to {verb}"
    ))
}

fn create_file(path: &Path) -> Result<(), CliError> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|error| CliError::io(format!("cannot create {}", parent.display()), error))?;
    }
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(_) => {
            say(&format!("created database {}", path.display()));
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(CliError::Exists(path.to_owned())),
        Err(error) => Err(CliError::io(format!("cannot create {}", path.display()), error)),
    }
}

/// Creates a DuckDB file by opening it: the engine writes its own header, and an empty file is
/// no DuckDB database. Fails when the file exists, as `create_file` does.
fn create_duckdb_file(path: &Path) -> Result<(), CliError> {
    if path.exists() {
        return Err(CliError::Exists(path.to_owned()));
    }
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|error| CliError::io(format!("cannot create {}", parent.display()), error))?;
    }
    drop(open_duckdb(Some(path))?);
    say(&format!("created database {}", path.display()));
    Ok(())
}

/// What a database file starts with, so a wrong path never deletes someone's file.
#[derive(Clone, Copy)]
enum FileKind {
    /// The first 16 bytes of every SQLite file (a Turso file has the same header).
    Sqlite,
    /// DuckDB's 8-byte checksum, then the 4-byte magic `DUCK` and the storage version.
    Duckdb,
}

impl FileKind {
    fn matches(self, header: &[u8]) -> bool {
        match self {
            Self::Sqlite => header == b"SQLite format 3\0",
            Self::Duckdb => header.get(8..12) == Some(b"DUCK"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Sqlite => "SQLite",
            Self::Duckdb => "DuckDB",
        }
    }
}

/// Fails unless `path` is a database of `kind`. A file that is not there is fine, as with `drop
/// database if exists`, and so is an empty one: `database:create` writes an empty SQLite file, and
/// SQLite reads it as an empty database.
fn require_database_file(path: &Path, kind: FileKind) -> Result<(), CliError> {
    let mut header = Vec::with_capacity(16);
    match fs::File::open(path) {
        Ok(file) => file
            .take(16)
            .read_to_end(&mut header)
            .map_err(|error| CliError::io(format!("cannot read {}", path.display()), error))?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(CliError::io(format!("cannot read {}", path.display()), error)),
    };
    if header.is_empty() || kind.matches(&header) {
        Ok(())
    } else {
        Err(CliError::Invalid(format!(
            "refusing to remove {}: it is not a {} database file",
            path.display(),
            kind.name()
        )))
    }
}

/// Removes the database file and the files kept beside it (`side_files` are suffixes), after
/// checking the file is a database of `kind`.
fn drop_file(path: &Path, side_files: &[&str], kind: FileKind) -> Result<(), CliError> {
    require_database_file(path, kind)?;
    let mut removed = false;
    let beside = side_files.iter().map(|suffix| {
        let mut name = OsString::from(path.as_os_str());
        name.push(suffix);
        name.into()
    });
    for file in std::iter::once(path.to_owned()).chain(beside) {
        match fs::remove_file(&file) {
            Ok(()) => removed = true,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(CliError::io(format!("cannot remove {}", file.display()), error)),
        }
    }
    if removed {
        say(&format!("dropped database {}", path.display()));
    } else {
        say(&format!("nothing to drop: {} does not exist", path.display()));
    }
    Ok(())
}

/// Drops every table and view of the current schema, the migration table included, and prints one
/// line for each. SQLite runs with `foreign_keys` off so the order does not matter, and puts the
/// setting back; Postgres drops with `cascade`, and DuckDB drops in passes and takes the sequences with the tables, since a key's default names one (below). Types, sequences (except on DuckDB), functions, and objects in other
/// schemas stay, except what depends on a table.
pub(crate) async fn drop_everything(session: &Session, migration_table: &str) -> Result<(), CliError> {
    let found = session
        .db
        .introspection()
        .get_tables_with(DatabaseMetadataOptions {
            with_internal_tables: true,
            migration_table: Some(migration_table.to_owned()),
        })
        .await?;
    let objects = in_current_schema(session, found).await?;
    let result = match session.engine {
        Engine::Postgres => drop_objects(session, &objects, true).await,
        Engine::Duckdb => match drop_duckdb_objects(session, &objects).await {
            Ok(()) => drop_duckdb_sequences(session).await,
            error => error,
        },
        Engine::Mysql => drop_mysql_objects(session, &objects).await,
        Engine::Mssql => drop_mssql_objects(session, &objects).await,
        Engine::Clickhouse => drop_clickhouse_objects(session, &objects).await,
        Engine::Sqlite => {
            let enabled = foreign_keys_enabled(session).await?;
            session.run(&statement("pragma foreign_keys = off", Vec::new())).await?;
            let result = drop_objects(session, &objects, false).await;
            if enabled {
                let restored = session.run(&statement("pragma foreign_keys = on", Vec::new())).await;
                result.and(restored.map(|_| ()))
            } else {
                result
            }
        }
    };
    result?;
    // A migration table in another schema (`audit.kiseri_migration`) is not in the current one.
    let (schema, name) = match migration_table.split_once('.') {
        Some((schema, name)) => (Some(schema), name),
        None => (None, migration_table),
    };
    session
        .run(&statement(
            "drop table if exists ",
            vec![table(schema, name), word(drop_suffix(session.engine))],
        ))
        .await?;
    Ok(())
}

/// What follows the name in a `drop table`.
fn drop_suffix(engine: Engine) -> &'static str {
    match engine {
        Engine::Postgres => " cascade",
        Engine::Clickhouse => CLICKHOUSE_DROP,
        Engine::Sqlite | Engine::Mysql | Engine::Mssql | Engine::Duckdb => "",
    }
}

/// The objects the introspector lists in the schema the connection writes to. SQLite has none; a
/// MySQL database is the schema, so the current one is the database the URL names.
async fn in_current_schema(session: &Session, found: Vec<TableMetadata>) -> Result<Vec<TableMetadata>, CliError> {
    let current_schema = match session.engine {
        Engine::Sqlite => return Ok(found),
        Engine::Postgres => "select current_schema()::text",
        Engine::Duckdb => "select current_schema()",
        Engine::Mysql => "select database()",
        Engine::Mssql => "select schema_name()",
        Engine::Clickhouse => "select currentDatabase()",
    };
    let rows = session.run(&statement(current_schema, Vec::new())).await?.rows;
    let current: Option<String> = match rows.first() {
        Some(row) => row.get(0)?,
        None => None,
    };
    Ok(found.into_iter().filter(|object| object.schema == current).collect())
}

async fn foreign_keys_enabled(session: &Session) -> Result<bool, CliError> {
    let rows = session.run(&statement("pragma foreign_keys", Vec::new())).await?.rows;
    Ok(match rows.first() {
        Some(row) => row.get::<i64>(0)? != 0,
        None => false,
    })
}

/// Views first, so a view never outlives the table it reads on a database without `cascade`.
async fn drop_objects(session: &Session, objects: &[TableMetadata], cascade_each: bool) -> Result<(), CliError> {
    let (views, tables): (Vec<_>, Vec<_>) = objects.iter().partition(|object| object.is_view);
    for object in views.into_iter().chain(tables) {
        let sql = if object.is_view {
            "drop view if exists "
        } else if object.is_foreign {
            "drop foreign table if exists "
        } else {
            "drop table if exists "
        };
        let mut parts = vec![table(object.schema.as_deref(), &object.name)];
        if cascade_each {
            parts.push(word(" cascade"));
        }
        session.run(&statement(sql, parts)).await?;
        say(&format!("dropped  {}", object.name));
    }
    Ok(())
}

/// DuckDB drops one object per statement and refuses a table that another table's foreign key
/// names, `cascade` or not. A pass drops what it can, and the next drops what that freed; a pass
/// that frees nothing fails with the database's own error.
async fn drop_duckdb_objects(session: &Session, objects: &[TableMetadata]) -> Result<(), CliError> {
    let (views, tables): (Vec<_>, Vec<_>) = objects.iter().partition(|object| object.is_view);
    let mut pending: Vec<_> = views.into_iter().chain(tables).collect();
    while !pending.is_empty() {
        let mut stuck = Vec::new();
        let mut first_error = None;
        for object in &pending {
            let sql = if object.is_view {
                "drop view if exists "
            } else {
                "drop table if exists "
            };
            match session
                .run(&statement(sql, vec![table(object.schema.as_deref(), &object.name)]))
                .await
            {
                Ok(_) => say(&format!("dropped  {}", object.name)),
                Err(error) => {
                    first_error.get_or_insert(error);
                    stuck.push(*object);
                }
            }
        }
        if let Some(error) = first_error.filter(|_| stuck.len() == pending.len()) {
            return Err(error);
        }
        pending = stuck;
    }
    Ok(())
}

/// Drops the sequences of the current schema, after their tables: DuckDB has no auto-increment, a key
/// defaults from a sequence a migration made, and a migration that runs again would find it there.
async fn drop_duckdb_sequences(session: &Session) -> Result<(), CliError> {
    let rows = session
        .run(&statement(
            "select sequence_name from duckdb_sequences() where database_name = current_database() \
             and schema_name = current_schema() and not temporary order by sequence_name",
            Vec::new(),
        ))
        .await?
        .rows;
    for row in rows {
        let name: String = row.get(0)?;
        session
            .run(&statement("drop sequence if exists ", vec![identifier(&name)]))
            .await?;
        say(&format!("dropped  {name}"));
    }
    Ok(())
}

/// Drops the views in one statement and the tables in another, so the server orders each group by
/// its foreign keys: MySQL has no `cascade`, and a table that others reference cannot go alone.
async fn drop_mysql_objects(session: &Session, objects: &[TableMetadata]) -> Result<(), CliError> {
    let (views, tables): (Vec<_>, Vec<_>) = objects.iter().partition(|object| object.is_view);
    for (sql, group) in [("drop view if exists ", views), ("drop table if exists ", tables)] {
        if group.is_empty() {
            continue;
        }
        let mut parts = Vec::new();
        for object in &group {
            if !parts.is_empty() {
                parts.push(word(", "));
            }
            parts.push(table(object.schema.as_deref(), &object.name));
        }
        session.run(&statement(sql, parts)).await?;
        for object in group {
            say(&format!("dropped  {}", object.name));
        }
    }
    Ok(())
}

/// Drops the foreign keys of the current schema's tables first, since SQL Server refuses to drop a
/// table another table's key names (it has no `cascade`), then the views and the tables one by one.
async fn drop_mssql_objects(session: &Session, objects: &[TableMetadata]) -> Result<(), CliError> {
    let keys = session
        .run(&statement(
            "select t.name, fk.name from sys.foreign_keys fk \
             join sys.tables t on t.object_id = fk.parent_object_id \
             where t.schema_id = schema_id() order by t.name, fk.name",
            Vec::new(),
        ))
        .await?
        .rows;
    for row in keys {
        let (table_name, key): (String, String) = (row.get(0)?, row.get(1)?);
        session
            .run(&statement(
                "alter table ",
                vec![table(None, &table_name), word(" drop constraint "), identifier(&key)],
            ))
            .await?;
    }
    drop_objects(session, objects, false).await
}

/// Drops the dictionaries of the current database, which `drop table` refuses, then the views, then
/// the tables. A materialized view takes the `.inner` table that holds its rows with it.
async fn drop_clickhouse_objects(session: &Session, objects: &[TableMetadata]) -> Result<(), CliError> {
    let rows = session
        .run(&statement(
            "select name from system.dictionaries where database = currentDatabase() order by name",
            Vec::new(),
        ))
        .await?
        .rows;
    let mut dictionaries: Vec<String> = Vec::new();
    for row in rows {
        dictionaries.push(row.get(0)?);
    }
    let (views, tables): (Vec<_>, Vec<_>) = objects
        .iter()
        .filter(|object| !dictionaries.contains(&object.name))
        .partition(|object| object.is_view);
    let named = |group: Vec<&TableMetadata>| group.into_iter().map(|object| object.name.clone()).collect::<Vec<_>>();
    for (sql, names) in [
        ("drop dictionary if exists ", dictionaries),
        ("drop view if exists ", named(views)),
        ("drop table if exists ", named(tables)),
    ] {
        for name in names {
            session
                .run(&statement(sql, vec![identifier(&name), word(CLICKHOUSE_DROP)]))
                .await?;
            if !name.starts_with(".inner") {
                say(&format!("dropped  {name}"));
            }
        }
    }
    Ok(())
}

fn say(line: &str) {
    let _ = writeln!(io::stdout(), "{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kiseri-cli-database-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_file_is_created_once_and_dropped_with_its_side_files() {
        let dir = scratch("file");
        let path = dir.join("data/hogwarts.db");
        create_file(&path).unwrap();
        assert!(path.is_file());
        assert!(matches!(create_file(&path), Err(CliError::Exists(_))));
        for suffix in ["-wal", "-shm"] {
            fs::write(dir.join(format!("data/hogwarts.db{suffix}")), "").unwrap();
        }
        drop_file(&path, &SQLITE_SIDE_FILES, FileKind::Sqlite).unwrap();
        assert!(fs::read_dir(dir.join("data")).unwrap().next().is_none());
        drop_file(&path, &SQLITE_SIDE_FILES, FileKind::Sqlite).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_that_is_not_a_sqlite_database_is_never_removed() {
        let dir = scratch("foreign");
        let notes = dir.join("notes.txt");
        fs::write(&notes, "the Marauder's Map").unwrap();
        let error = drop_file(&notes, &SQLITE_SIDE_FILES, FileKind::Sqlite)
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a SQLite database"), "{error}");
        assert_eq!(fs::read_to_string(&notes).unwrap(), "the Marauder's Map");

        let short = dir.join("short.db");
        fs::write(&short, "SQLite").unwrap();
        assert!(drop_file(&short, &SQLITE_SIDE_FILES, FileKind::Sqlite).is_err() && short.is_file());

        let real = dir.join("hogwarts.db");
        let mut bytes = b"SQLite format 3\0".to_vec();
        bytes.extend_from_slice(&[0; 100]);
        fs::write(&real, bytes).unwrap();
        drop_file(&real, &SQLITE_SIDE_FILES, FileKind::Sqlite).unwrap();
        assert!(!real.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_turso_file_goes_with_its_log() {
        let dir = scratch("turso");
        let path = dir.join("hogwarts.db");
        create_file(&path).unwrap();
        fs::write(dir.join("hogwarts.db-log"), "").unwrap();
        fs::write(dir.join("hogwarts.db-notes"), "").unwrap();
        drop_file(&path, &TURSO_SIDE_FILES, FileKind::Sqlite).unwrap();
        let left: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["hogwarts.db-notes"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_duckdb_file_goes_with_its_log_and_a_foreign_file_stays() {
        let dir = scratch("duckdb");
        let notes = dir.join("notes.txt");
        fs::write(&notes, "the Marauder's Map").unwrap();
        let error = drop_file(&notes, &DUCKDB_SIDE_FILES, FileKind::Duckdb)
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a DuckDB database"), "{error}");
        // A SQLite file is no DuckDB file either.
        let lite = dir.join("lite.db");
        fs::write(&lite, b"SQLite format 3\0 and more bytes").unwrap();
        assert!(drop_file(&lite, &DUCKDB_SIDE_FILES, FileKind::Duckdb).is_err() && lite.is_file());

        let real = dir.join("hogwarts.db");
        let mut bytes = vec![0xAB; 8];
        bytes.extend_from_slice(b"DUCK");
        bytes.extend_from_slice(&[0; 100]);
        fs::write(&real, bytes).unwrap();
        fs::write(dir.join("hogwarts.db.wal"), "").unwrap();
        fs::write(dir.join("hogwarts.db.notes"), "").unwrap();
        drop_file(&real, &DUCKDB_SIDE_FILES, FileKind::Duckdb).unwrap();
        assert!(!real.exists() && !dir.join("hogwarts.db.wal").exists());
        assert!(dir.join("hogwarts.db.notes").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_libsql_database_cannot_be_created_or_dropped() {
        let target = Target::Libsql {
            url: "http://127.0.0.1:8080".to_owned(),
            token: None,
        };
        for verb in ["create", "drop", "reset"] {
            let error = manageable(&target, verb).unwrap_err().to_string();
            assert!(error.contains(&format!("cannot {verb} a libSQL database")), "{error}");
        }
        assert!(manageable(&Target::TursoMemory, "create").is_ok());
    }

    #[test]
    fn the_database_name_comes_from_the_url() {
        assert_eq!(database_name("postgres://harry@localhost/hogwarts").unwrap(), "hogwarts");
        assert!(database_name("postgres://localhost").is_err());
    }
}
