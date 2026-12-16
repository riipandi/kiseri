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

    /// A command line clap refused: exit 2.
    pub(crate) fn usage_error(self) -> Self {
        assert_eq!(
            self.code, 2,
            "expected exit 2\nstdout: {}\nstderr: {}",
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
        use kiseri::introspection::DatabaseMetadataOptions;
        use kiseri_sqlite::{SqliteDialect, SqliteDriver};

        let db = kiseri::Kiseri::new(SqliteDialect::new(SqliteDriver::open(self.dir.join("hogwarts.db")).unwrap()));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let tables = runtime
            .block_on(db.introspection().get_tables_with(DatabaseMetadataOptions {
                with_internal_tables: true,
                ..Default::default()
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

pub(crate) const CREATE_WIZARD: &str = "-- +kiseri-up\ncreate table wizard (id integer primary key, first_name text not null);\n\n-- +kiseri-down\ndrop table wizard;\n";
pub(crate) const CREATE_HOUSE: &str = "-- +kiseri-up\ncreate table house (id integer primary key, name text not null);\n\n-- +kiseri-down\ndrop table house;\n";
pub(crate) const CREATE_SPELL: &str = "-- +kiseri-up\ncreate table spell (id integer primary key, name text not null);\n\n-- +kiseri-down\ndrop table spell;\n";

/// Runs one statement against the SQLite database of a project, through the library.
#[cfg(feature = "sqlite")]
pub(crate) fn sqlite_execute(project: &Project, sql: &'static str) {
    use kiseri::dialect::Dialect;
    use kiseri::operation_node::{RawNode, RootNode};
    use kiseri_sqlite::SqliteDialect;

    let dialect = SqliteDialect::new(kiseri_sqlite::SqliteDriver::open(project.dir.join("hogwarts.db")).unwrap());
    let query = dialect
        .create_query_compiler()
        .compile_query(&RootNode::Raw(RawNode::new(sql, Vec::new())), kiseri::QueryId::new())
        .unwrap();
    let driver = dialect.create_driver();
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

/// A Postgres database name on the `DATABASE_URL` server that no other run uses, created and
/// dropped through `kiseri database:create` and `database:drop`. It is dropped when the value
/// drops, whether or not the test created it.
#[cfg(feature = "postgres")]
pub(crate) struct ScratchDatabase {
    pub(crate) url: String,
}

#[cfg(feature = "postgres")]
impl ScratchDatabase {
    /// Reserves a name made of `prefix`, the process, a counter, and the clock, and appends
    /// `suffix` (which may need quoting as an identifier) to it. Nothing is created yet.
    pub(crate) fn reserve(prefix: &str, suffix: &str) -> Self {
        let base = std::env::var("DATABASE_URL").expect("DATABASE_URL must name the Postgres server for these tests");
        let name = format!("{}{suffix}", unique(prefix).replace('-', "_"));
        Self {
            url: with_database(&base, &percent_encode(&name)),
        }
    }

    /// Reserves a name and creates the database.
    pub(crate) fn create(prefix: &str) -> Self {
        let database = Self::reserve(prefix, "");
        database.cli(&["database:create"]).ok();
        database
    }

    fn cli(&self, args: &[&str]) -> Run {
        let mut all = vec!["--database-url", self.url.as_str()];
        all.extend_from_slice(args);
        run(&std::env::temp_dir(), &all)
    }

    /// Runs one statement in the database.
    pub(crate) fn execute(&self, sql: &'static str) {
        use kiseri::dialect::Dialect;
        use kiseri::operation_node::{RawNode, RootNode};
        use kiseri_postgres::PostgresDialect;

        let dialect = PostgresDialect::new(kiseri_postgres::PostgresDriver::connect(&self.url).unwrap());
        let query = dialect
            .create_query_compiler()
            .compile_query(&RootNode::Raw(RawNode::new(sql, Vec::new())), kiseri::QueryId::new())
            .unwrap();
        let driver = dialect.create_driver();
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
        self.tables_in("public")
    }

    pub(crate) fn tables_in(&self, schema: &str) -> Vec<String> {
        use kiseri::introspection::DatabaseMetadataOptions;
        use kiseri_postgres::PostgresDialect;

        let driver = kiseri_postgres::PostgresDriver::connect(&self.url).unwrap();
        let db = kiseri::Kiseri::new(PostgresDialect::new(driver));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mut tables: Vec<String> = runtime
            .block_on(db.introspection().get_tables_with(DatabaseMetadataOptions {
                with_internal_tables: true,
                ..Default::default()
            }))
            .unwrap()
            .into_iter()
            .filter(|table| table.schema.as_deref() == Some(schema))
            .map(|table| table.name)
            .collect();
        tables.sort();
        tables
    }
}

#[cfg(feature = "postgres")]
impl Drop for ScratchDatabase {
    fn drop(&mut self) {
        // The server may still be closing the last session of a test's connection; try again.
        for _ in 0..50 {
            if self.cli(&["database:drop", "--force"]).code == 0 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

/// `url` with its path replaced by `/<database>` (already percent-encoded); the query string stays.
#[cfg(feature = "postgres")]
pub(crate) fn with_database(url: &str, database: &str) -> String {
    let (scheme, rest) = url.split_once("://").expect("DATABASE_URL is a postgres:// URL");
    let (authority, tail) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let query = tail.find('?').map_or("", |at| &tail[at..]);
    format!("{scheme}://{authority}/{database}{query}")
}

#[cfg(feature = "postgres")]
fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' | b'.' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
