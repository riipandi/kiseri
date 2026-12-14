//! A scratch project on disk and the built `kiseri` binary to run in it.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A folder under the system temp dir with its own `kiseri.toml`, removed when the value drops.
pub(crate) struct Project {
    pub(crate) dir: PathBuf,
}

/// What one run of the binary did.
pub(crate) struct Run {
    pub(crate) code: i32,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

impl Run {
    pub(crate) fn ok(self) -> Self {
        assert_eq!(
            self.code, 0,
            "expected success\nstdout: {}\nstderr: {}",
            self.stdout, self.stderr
        );
        self
    }

    pub(crate) fn failed(self) -> Self {
        assert_eq!(
            self.code, 1,
            "expected exit 1\nstdout: {}\nstderr: {}",
            self.stdout, self.stderr
        );
        self
    }

    pub(crate) fn lines(&self) -> Vec<&str> {
        self.stdout.lines().collect()
    }
}

fn unique(name: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    format!(
        "kiseri-cli-{name}-{}-{}-{nanos}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

impl Project {
    /// A project whose `kiseri.toml` points at `database_url`.
    pub(crate) fn with_url(name: &str, database_url: &str) -> Self {
        let dir = std::env::temp_dir().join(unique(name));
        std::fs::create_dir_all(dir.join("migrations")).unwrap();
        let project = Self {
            dir: std::fs::canonicalize(dir).unwrap(),
        };
        project.write("kiseri.toml", &format!("database_url = \"{database_url}\"\n"));
        project
    }

    /// A project on a SQLite file inside its own folder.
    pub(crate) fn sqlite(name: &str) -> Self {
        Self::with_url(name, "sqlite:hogwarts.db")
    }

    pub(crate) fn write(&self, relative: &str, text: &str) {
        let path = self.dir.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub(crate) fn read(&self, relative: &str) -> String {
        std::fs::read_to_string(self.dir.join(relative)).unwrap()
    }

    pub(crate) fn exists(&self, relative: &str) -> bool {
        self.dir.join(relative).exists()
    }

    /// The names in a folder of the project, sorted.
    pub(crate) fn list(&self, relative: &str) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir.join(relative))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Runs `kiseri <args>` in the project with no terminal on stdin and no `DATABASE_URL`, so
    /// the host's environment never reaches the database.
    pub(crate) fn kiseri(&self, args: &[&str]) -> Run {
        run(&self.dir, args)
    }

    /// The tables and views of the SQLite database, through the library.
    #[cfg(feature = "sqlite")]
    pub(crate) fn tables(&self) -> Vec<String> {
        use kiseri::dialect::sqlite::SqliteDialect;
        use kiseri::introspection::DatabaseMetadataOptions;
        use kiseri_sqlite::SqliteDriver;

        let db = kiseri::Kiseri::new(SqliteDialect::new(SqliteDriver::open(self.dir.join("hogwarts.db")).unwrap()));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let tables = runtime
            .block_on(db.introspection().get_tables_with(DatabaseMetadataOptions {
                with_internal_tables: true,
            }))
            .unwrap();
        tables.into_iter().map(|table| table.name).collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(crate) fn run(dir: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_kiseri"))
        .args(args)
        .current_dir(dir)
        .env_remove("DATABASE_URL")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    Run {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

pub(crate) const CREATE_WIZARD: &str = "-- +kiseri Up\ncreate table wizard (id integer primary key, first_name text not null);\n\n-- +kiseri Down\ndrop table wizard;\n";
pub(crate) const CREATE_HOUSE: &str = "-- +kiseri Up\ncreate table house (id integer primary key, name text not null);\n\n-- +kiseri Down\ndrop table house;\n";
pub(crate) const CREATE_SPELL: &str = "-- +kiseri Up\ncreate table spell (id integer primary key, name text not null);\n\n-- +kiseri Down\ndrop table spell;\n";

/// A Postgres database this test created, dropped when the value drops. Its name carries the
/// process id, a counter, and the clock, so no two runs share one.
#[cfg(feature = "postgres")]
pub(crate) struct ScratchDatabase {
    pub(crate) url: String,
    name: String,
    admin_url: String,
}

#[cfg(feature = "postgres")]
impl ScratchDatabase {
    /// Creates a database on the server `DATABASE_URL` names.
    pub(crate) fn create(prefix: &str) -> Self {
        let base = std::env::var("DATABASE_URL").expect("DATABASE_URL must name the Postgres server for these tests");
        let name = unique(prefix).replace('-', "_");
        let scratch = Self {
            url: with_database(&base, &name),
            admin_url: with_database(&base, "postgres"),
            name,
        };
        scratch.execute("create database ", None);
        scratch
    }

    fn execute(&self, sql: &'static str, suffix: Option<&'static str>) {
        use kiseri::dialect::Dialect;
        use kiseri::dialect::postgres::PostgresDialect;
        use kiseri::driver::Driver;
        use kiseri::operation_node::{ExpressionNode, IdentifierNode, RawNode, RootNode};
        use kiseri::{CompiledQuery, QueryId};

        let mut parameters = vec![ExpressionNode::Identifier(IdentifierNode {
            name: self.name.clone(),
        })];
        parameters.extend(suffix.map(|text| ExpressionNode::Raw(RawNode::new(text, Vec::new()))));
        let node = RootNode::Raw(RawNode::new(sql, parameters));
        let query: CompiledQuery = PostgresDialect::compile_only()
            .create_query_compiler()
            .compile_query(&node, QueryId::new())
            .unwrap();
        let driver = kiseri_postgres::PostgresDriver::connect(&self.admin_url).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let mut connection = driver.acquire_connection().await.unwrap();
            connection.execute_query(&query).await.unwrap();
            driver.release_connection(connection).await.unwrap();
        });
    }

    /// The tables and views in the `public` schema, the migration table included.
    pub(crate) fn tables(&self) -> Vec<String> {
        use kiseri::dialect::postgres::PostgresDialect;
        use kiseri::introspection::DatabaseMetadataOptions;

        let driver = kiseri_postgres::PostgresDriver::connect(&self.url).unwrap();
        let db = kiseri::Kiseri::new(PostgresDialect::new(driver));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mut tables: Vec<String> = runtime
            .block_on(db.introspection().get_tables_with(DatabaseMetadataOptions {
                with_internal_tables: true,
            }))
            .unwrap()
            .into_iter()
            .filter(|table| table.schema.as_deref() == Some("public"))
            .map(|table| table.name)
            .collect();
        tables.sort();
        tables
    }
}

#[cfg(feature = "postgres")]
impl Drop for ScratchDatabase {
    fn drop(&mut self) {
        // `force` ends any session the failed test left open.
        self.execute("drop database if exists ", Some(" with (force)"));
    }
}

/// `url` with its path replaced by `/<database>`; the query string stays.
#[cfg(feature = "postgres")]
fn with_database(url: &str, database: &str) -> String {
    let (scheme, rest) = url.split_once("://").expect("DATABASE_URL is a postgres:// URL");
    let (authority, tail) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let query = tail.find('?').map_or("", |at| &tail[at..]);
    format!("{scheme}://{authority}/{database}{query}")
}
