use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use kiseri::Kiseri;

use crate::cli::GlobalArgs;
use crate::config::{Config, Naming};
use crate::dotenv;
use crate::error::CliError;
use crate::runner;
use crate::session::Session;
use crate::url::{Target, Token, mask_url};

const CONFIG_FILE: &str = "kiseri.toml";
const ENV_FILE: &str = ".env";
const DEFAULT_MIGRATIONS_DIR: &str = "migrations";
const DEFAULT_SEEDS_DIR: &str = "seeds";
const DEFAULT_SCHEMA_OUTPUT: &str = "src/schema.rs";
const DEFAULT_TABLE: &str = "kiseri_migration";
/// The variable a libSQL auth token comes from when the URL has none (the Turso CLI's name).
const TOKEN_VARIABLE: &str = "TURSO_AUTH_TOKEN";

/// Everything a command needs to know about where it runs: the working directory, the config file
/// and its settings, the `.env` beside it, and how to find the database. Build it with
/// [`resolve`](Self::resolve).
///
/// Since v0.1.0.
pub struct Context {
    working_dir: PathBuf,
    config_file: Option<PathBuf>,
    config_dir: PathBuf,
    settings: Settings,
    database_url: Option<String>,
    transaction_pooler: bool,
    flag_url: Option<String>,
    env_file: Option<PathBuf>,
    env: Env,
}

struct Settings {
    migrations_dir: PathBuf,
    seeds_dir: PathBuf,
    schema_output: PathBuf,
    table: String,
    naming: Naming,
    allow_unordered: bool,
    runner: Option<Vec<String>>,
}

/// The process environment and the env file (the `.env` beside the config, or the one `--env-file`
/// names). The process wins over the `.env`; the file wins over the process when `--env-file` named
/// it. Never printed.
struct Env {
    process: HashMap<String, String>,
    dotenv: HashMap<String, String>,
    file_wins: bool,
}

impl Env {
    fn get(&self, name: &str) -> Option<&str> {
        let (process, dotenv) = (self.process.get(name), self.dotenv.get(name));
        if self.file_wins {
            dotenv.or(process)
        } else {
            process.or(dotenv)
        }
        .map(String::as_str)
    }

    /// Replaces each `${NAME}` in `value` with the variable's value. A lone `$` stays as it is, since
    /// passwords contain it.
    fn expand(&self, key: &str, value: &str) -> Result<String, CliError> {
        let mut out = String::with_capacity(value.len());
        let mut rest = value;
        while let Some(start) = rest.find("${") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            let end = after
                .find('}')
                .ok_or_else(|| CliError::config(format!("`{key}` has a `${{` that is never closed")))?;
            let name = &after[..end];
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(CliError::config(format!("`{key}` has a malformed `${{...}}` reference")));
            }
            let found = self.get(name).ok_or_else(|| {
                CliError::config(format!(
                    "`{key}` reads ${{{name}}}, which is set neither in the environment nor in {ENV_FILE}"
                ))
            })?;
            out.push_str(found);
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        Ok(out)
    }
}

impl Context {
    /// Finds `kiseri.toml` and the `.env` beside it, as `kiseri` does: `--dir` moves the working
    /// directory, `-c` names the config file, and otherwise the nearest `kiseri.toml` at or above
    /// the working directory is used. Without one, every setting has its default and the working
    /// directory stands in for the config directory. `--env-file` replaces the `.env` and wins over
    /// the process environment; a missing one is an error. A malformed config or env file is an
    /// error; a missing database URL is not, because only some commands connect.
    ///
    /// Since v0.1.0.
    pub fn resolve(global: &GlobalArgs) -> Result<Self, CliError> {
        let cwd = std::env::current_dir().map_err(|e| CliError::io("cannot read the working directory", e))?;
        let process = std::env::vars_os()
            .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
            .collect();
        Self::resolve_in(&cwd, global, process, true)
    }

    /// Only the working directory and the flags, for commands that read no configuration (`init`
    /// writes it; `completions` needs none), so a broken config above cannot block them.
    pub(crate) fn bare(global: &GlobalArgs) -> Result<Self, CliError> {
        let cwd = std::env::current_dir().map_err(|e| CliError::io("cannot read the working directory", e))?;
        Self::resolve_in(&cwd, global, HashMap::new(), false)
    }

    fn resolve_in(
        cwd: &Path,
        global: &GlobalArgs,
        process: HashMap<String, String>,
        load: bool,
    ) -> Result<Self, CliError> {
        let working_dir = match &global.dir {
            Some(dir) => enter(&cwd.join(dir))?,
            None => cwd.to_path_buf(),
        };
        let config_file = if !load {
            None
        } else if let Some(file) = &global.config {
            let path = working_dir.join(file);
            let found = fs::canonicalize(&path)
                .map_err(|e| CliError::io(format!("cannot use the config file {}", path.display()), e))?;
            Some(found)
        } else {
            working_dir
                .ancestors()
                .map(|dir| dir.join(CONFIG_FILE))
                .find(|path| path.is_file())
        };
        let config_dir = match config_file.as_deref().and_then(Path::parent) {
            Some(dir) => dir.to_path_buf(),
            None => working_dir.clone(),
        };
        let config = match &config_file {
            Some(path) => {
                let text =
                    fs::read_to_string(path).map_err(|e| CliError::io(format!("cannot read {}", path.display()), e))?;
                Config::parse(&text).map_err(|e| CliError::config(format!("{}: {e}", path.display())))?
            }
            None => Config::default(),
        };
        let env_file = global
            .env_file
            .as_ref()
            .filter(|_| load)
            .map(|file| working_dir.join(file));
        let dotenv = match (&env_file, load) {
            (Some(path), _) => read_env_file(path)?,
            (None, true) => read_dotenv(&config_dir.join(ENV_FILE))?,
            (None, false) => HashMap::new(),
        };
        let env = Env {
            process,
            dotenv,
            file_wins: env_file.is_some(),
        };

        let expand_path = |key: &str, value: Option<&String>, default: &str| -> Result<PathBuf, CliError> {
            let value = match value {
                Some(value) => env.expand(key, value)?,
                None => default.to_owned(),
            };
            Ok(config_dir.join(value))
        };
        let settings = Settings {
            migrations_dir: confine_to_project(
                &config_dir,
                "migrations.dir",
                expand_path("migrations.dir", config.migrations.dir.as_ref(), DEFAULT_MIGRATIONS_DIR)?,
            )?,
            seeds_dir: confine_to_project(
                &config_dir,
                "seeds.dir",
                expand_path("seeds.dir", config.seeds.dir.as_ref(), DEFAULT_SEEDS_DIR)?,
            )?,
            schema_output: expand_path("schema.output", config.schema.output.as_ref(), DEFAULT_SCHEMA_OUTPUT)?,
            table: match &config.migrations.table {
                Some(table) => env.expand("migrations.table", table)?,
                None => DEFAULT_TABLE.to_owned(),
            },
            naming: config.migrations.naming,
            allow_unordered: config.migrations.allow_unordered,
            runner: config
                .migrations
                .runner
                .as_ref()
                .map(|runner| {
                    // Split first, expand each word after: a value with spaces stays one word.
                    runner::split(runner)?
                        .iter()
                        .map(|word| env.expand("migrations.runner", word))
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?,
        };
        Ok(Self {
            working_dir,
            config_file,
            config_dir,
            settings,
            database_url: config.database_url,
            transaction_pooler: config.transaction_pooler,
            flag_url: global.database_url.clone(),
            env_file,
            env,
        })
    }

    /// The directory commands run in: the working directory, or the one `--dir` named.
    ///
    /// Since v0.1.0.
    pub fn working_dir(&self) -> &Path {
        &self.working_dir
    }

    /// The `kiseri.toml` in use, or `None` when none was found.
    ///
    /// Since v0.1.0.
    pub fn config_file(&self) -> Option<&Path> {
        self.config_file.as_deref()
    }

    /// The directory holding the config file, which every relative path in it resolves against; the
    /// working directory when there is no config file.
    ///
    /// Since v0.1.0.
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// The migrations folder (`[migrations] dir`, default `migrations`), as an absolute path.
    ///
    /// Since v0.1.0.
    pub fn migrations_dir(&self) -> &Path {
        &self.settings.migrations_dir
    }

    /// The seeds folder (`[seeds] dir`, default `seeds`), as an absolute path.
    ///
    /// Since v0.1.0.
    pub fn seeds_dir(&self) -> &Path {
        &self.settings.seeds_dir
    }

    /// The file `schema:generate` writes (`[schema] output`, default `src/schema.rs`), as an absolute path.
    pub(crate) fn schema_output(&self) -> &Path {
        &self.settings.schema_output
    }

    /// The table that records applied migrations (`[migrations] table`, default `kiseri_migration`).
    ///
    /// Since v0.1.0.
    pub fn migration_table(&self) -> &str {
        &self.settings.table
    }

    /// How a new migration file is versioned (`[migrations] naming`, default sequential).
    ///
    /// Since v0.1.0.
    pub fn naming(&self) -> Naming {
        self.settings.naming
    }

    /// Whether `[migrations] allow_unordered` is set.
    ///
    /// Since v0.1.0.
    pub fn allow_unordered(&self) -> bool {
        self.settings.allow_unordered
    }

    /// The command that runs Rust migrations (`[migrations] runner`), when one is configured: the
    /// program and its arguments. The text is split into words as a shell would, then `${VAR}` is
    /// expanded inside each word, so a value that holds spaces stays one word.
    ///
    /// Since v0.1.0.
    pub fn runner(&self) -> Option<&[String]> {
        self.settings.runner.as_deref()
    }

    /// The env file `--env-file` named, as an absolute path, for the runner.
    pub(crate) fn env_file(&self) -> Option<&Path> {
        self.env_file.as_deref()
    }

    /// Whether `transaction_pooler` in the config names a pooler. It describes the project's own URL,
    /// so it does not apply to one from `--database-url`: that is how a migration gets past the
    /// pooler.
    pub(crate) fn transaction_pooler(&self) -> bool {
        self.transaction_pooler && self.flag_url.is_none()
    }

    /// Opens the database. The URL is the first of: `--database-url`; `database_url` in the config
    /// (after `${VAR}` expansion); `DATABASE_URL` in the environment; `DATABASE_URL` in the `.env`
    /// beside the config. With `--env-file`, the file takes the place of the `.env` and is read before
    /// the environment. The scheme picks the driver (`clickhouse://`, `clickhouses://`, `mssql://`, `mysql://`, `mariadb://`, `postgres://`, `postgresql://`,
    /// `sqlite:<path>`, `sqlite://<path>`, `sqlite::memory:`, `turso:<path>`, `turso://<path>`,
    /// `turso::memory:`, `duckdb:<path>`, `duckdb://<path>`, `duckdb::memory:`, `http://`, `https://`,
    /// `libsql://`); a relative SQLite, Turso, or DuckDB path resolves against the config directory. A Postgres URL's `sslmode` picks the TLS: `disable`
    /// stays in the clear, `prefer` (the default) and `require` encrypt without checking the
    /// certificate, as libpq does, and `verify-ca` and `verify-full` check it against the bundled
    /// Mozilla roots and the certificates of the PEM file `sslrootcert` names (a relative path resolves
    /// against the config directory; `verify-ca` leaves the host name unchecked); `allow` and any other
    /// value are refused. A host under `neon.tech` is never reached in the clear: with `disable` its
    /// certificate is checked as with `verify-full`. A Postgres pooler in transaction mode is named by
    /// `transaction_pooler = true` in the config (not for a URL from `--database-url`), or recognized by
    /// the host of a pooled Neon URL. A `mysql://` or `mariadb://` URL takes `sslrootcert` too, with `require_ssl=true`.
    /// A `mssql://` URL takes `encrypt` (`true`, `false`, or `strict`), `trust_server_certificate`, and
    /// `application_name`. A `clickhouse://` URL is plain HTTP and a `clickhouses://` URL is TLS, checked
    /// against the bundled Mozilla roots; neither takes parameters. A libSQL URL takes its auth token from the
    /// `authToken` query parameter, else from `TURSO_AUTH_TOKEN` in the environment or `.env`, which
    /// goes only to a local host (any other `http://` host is refused). A
    /// driver this build compiled out fails and names its Cargo feature. Nothing printed from here
    /// shows a password or a token.
    ///
    /// A `mysql://` or `mariadb://` URL gets the dialect of the server it reaches, MySQL or
    /// MariaDB, read from its version, so this call reaches the server and a wrong host or
    /// password fails here. Call it inside a tokio runtime.
    ///
    /// Since v0.1.0. Async, and detecting the MySQL flavor, since v0.4.0.
    pub async fn connect(&self) -> Result<Kiseri, CliError> {
        Ok(self.open().await?.db)
    }

    /// `connect`, plus a way to run the DDL the schema builders lack.
    pub(crate) async fn open(&self) -> Result<Session, CliError> {
        match self.target()? {
            Target::Postgres(url) => open_postgres(&url, &self.config_dir, self.transaction_pooler()),
            Target::Mysql(url) => open_mysql_detected(&url, &self.config_dir).await,
            Target::Mssql(url) => open_mssql(&url),
            Target::Clickhouse(url) => open_clickhouse(&url),
            Target::SqliteMemory => open_sqlite(None),
            Target::SqliteFile(path) => open_sqlite(Some(&path)),
            Target::TursoMemory => open_turso(None),
            Target::TursoFile(path) => open_turso(Some(&path)),
            Target::DuckdbMemory => open_duckdb(None),
            Target::DuckdbFile(path) => open_duckdb(Some(&path)),
            Target::Libsql { url, token } => {
                let token = self.libsql_token(&url, token.as_ref())?;
                open_libsql(&url, token)
            }
        }
    }

    /// The auth token of a libSQL URL: the one in the URL, else `TURSO_AUTH_TOKEN`. An empty one is
    /// none. The ambient token goes only to a local host or over TLS: an `http://` URL to any other
    /// host is refused, since a variable set for one database must not leak to another. A token
    /// written in the URL is the owner's choice and passes (with a warning when it opens).
    fn libsql_token<'a>(&'a self, url: &str, from_url: Option<&'a Token>) -> Result<Option<&'a str>, CliError> {
        if let Some(token) = from_url.map(Token::expose).filter(|token| !token.is_empty()) {
            return Ok(Some(token));
        }
        let Some(token) = self.env.get(TOKEN_VARIABLE).filter(|token| !token.is_empty()) else {
            return Ok(None);
        };
        let address = crate::url::LibsqlAddress::parse(url);
        if address.sends_token_in_clear(true) {
            return Err(CliError::config(format!(
                "refusing to send {TOKEN_VARIABLE} to {} over plain `http://`: the token would cross the network in clear text. Use a `libsql://` or `https://` URL, or write the token in this URL as `?authToken=` if you accept that",
                address.host
            )));
        }
        Ok(Some(token))
    }

    pub(crate) fn target(&self) -> Result<Target, CliError> {
        let url = if let Some(url) = &self.flag_url {
            url.clone()
        } else if let Some(url) = &self.database_url {
            self.env.expand("database_url", url)?
        } else if let Some(url) = self.env.get("DATABASE_URL") {
            url.to_owned()
        } else {
            return Err(CliError::config(
                "no database URL: pass --database-url, set `database_url` in kiseri.toml, or set DATABASE_URL in the environment or .env",
            ));
        };
        Target::parse(&url, &self.config_dir)
    }
}

impl fmt::Debug for Context {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let url = self.flag_url.as_deref().or(self.database_url.as_deref()).map(mask_url);
        f.debug_struct("Context")
            .field("working_dir", &self.working_dir)
            .field("config_file", &self.config_file)
            .field("migrations_dir", &self.settings.migrations_dir)
            .field("seeds_dir", &self.settings.seeds_dir)
            .field("table", &self.settings.table)
            .field("database_url", &url)
            .finish_non_exhaustive()
    }
}

/// Keeps a migrations or seeds folder inside the project. A path that leaves `config_dir` after
/// normalization, and a symlink, are refused.
fn confine_to_project(config_dir: &Path, key: &str, path: PathBuf) -> Result<PathBuf, CliError> {
    let root = resolve_existing_or_lexical(config_dir)?;
    if is_symlink(&path) {
        return Err(CliError::config(format!(
            "{key}: `{}` is a symlink; use a real folder",
            path.display()
        )));
    }
    let resolved = resolve_existing_or_lexical(&path)?;
    if !resolved.starts_with(&root) {
        return Err(CliError::config(format!(
            "{key}: `{}` leaves the project `{}`",
            path.display(),
            root.display()
        )));
    }
    Ok(path)
}

/// Canonical form of `path` when it or an ancestor exists, so a missing folder still compares
/// against a canonical project root (`/var` vs `/private/var` on macOS).
fn resolve_existing_or_lexical(path: &Path) -> Result<PathBuf, CliError> {
    if path.exists() {
        return fs::canonicalize(path).map_err(|error| CliError::io(format!("cannot read {}", path.display()), error));
    }
    let absolute = path_absolute(path)?;
    let mut missing = Vec::new();
    let mut current = absolute.as_path();
    loop {
        if current.exists() {
            let mut resolved = fs::canonicalize(current)
                .map_err(|error| CliError::io(format!("cannot read {}", current.display()), error))?;
            for name in missing.iter().rev() {
                resolved.push(name);
            }
            return Ok(normalize(&resolved));
        }
        let Some(name) = current.file_name() else {
            return Ok(normalize(&absolute));
        };
        missing.push(name.to_os_string());
        let Some(parent) = current.parent() else {
            return Ok(normalize(&absolute));
        };
        if parent == current {
            return Ok(normalize(&absolute));
        }
        current = parent;
    }
}

fn path_absolute(path: &Path) -> Result<PathBuf, CliError> {
    std::path::absolute(path).map_err(|error| CliError::io(format!("cannot read {}", path.display()), error))
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => out.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
        }
    }
    out
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink())
}

fn enter(path: &Path) -> Result<PathBuf, CliError> {
    let dir =
        fs::canonicalize(path).map_err(|e| CliError::io(format!("cannot use the directory {}", path.display()), e))?;
    if dir.is_dir() {
        Ok(dir)
    } else {
        Err(CliError::config(format!("{} is not a directory", path.display())))
    }
}

/// An env file the user named: unlike the default `.env`, it must exist.
fn read_env_file(path: &Path) -> Result<HashMap<String, String>, CliError> {
    let text = fs::read_to_string(path)
        .map_err(|e| CliError::io(format!("cannot read the env file {}", path.display()), e))?;
    dotenv::parse(&text).map_err(|e| CliError::config(format!("{}: {e}", path.display())))
}

fn read_dotenv(path: &Path) -> Result<HashMap<String, String>, CliError> {
    match fs::read_to_string(path) {
        Ok(text) => dotenv::parse(&text).map_err(|e| CliError::config(format!("{}: {e}", path.display()))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(HashMap::new()),
        Err(error) => Err(CliError::io(format!("cannot read {}", path.display()), error)),
    }
}

/// `transaction_pooler` turns on the driver's setting of that name; without it the host decides.
#[cfg(feature = "postgres")]
pub(crate) fn open_postgres(url: &str, base: &Path, transaction_pooler: bool) -> Result<Session, CliError> {
    use kiseri_postgres::{PostgresDialect, PostgresDriver, TokioRuntime};
    let tls = crate::tls::prepare(url, base)?;
    let mut builder = PostgresDriver::builder(&tls.url).runtime(TokioRuntime::new());
    if transaction_pooler {
        builder = builder.transaction_pooler(true);
    }
    if let Some(connector) = crate::tls::connector(tls.mode, tls.roots.as_ref())? {
        builder = builder.tls(connector);
    }
    Ok(Session::new(
        PostgresDialect::new(builder.build()?),
        crate::session::Engine::Postgres,
    ))
}

#[cfg(not(feature = "postgres"))]
pub(crate) fn open_postgres(_: &str, _: &Path, _: bool) -> Result<Session, CliError> {
    Err(missing_driver("Postgres", "postgres"))
}

/// Opens MySQL or MariaDB with the dialect the scheme names, without asking the server: the
/// maintenance connection of `database:create` and `database:drop` runs no SQL that differs. The
/// driver keeps the handle of the runtime it is built in, so this runs inside the one that runs the
/// command.
#[cfg(feature = "mysql")]
pub(crate) fn open_mysql(url: &str, base: &Path) -> Result<Session, CliError> {
    use kiseri_mysql::{MariadbDialect, MysqlDialect};
    let driver = mysql_driver(url, base)?.build()?;
    let mariadb = url
        .trim()
        .split_once(':')
        .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case("mariadb"));
    Ok(if mariadb {
        Session::new(MariadbDialect::new(driver), crate::session::Engine::Mysql)
    } else {
        Session::new(MysqlDialect::new(driver), crate::session::Engine::Mysql)
    })
}

#[cfg(not(feature = "mysql"))]
pub(crate) fn open_mysql(_: &str, _: &Path) -> Result<Session, CliError> {
    Err(missing_driver("MySQL", "mysql"))
}

/// Opens MySQL or MariaDB, whichever the server is: `kiseri_mysql::connect` reads its version, so
/// a wrong host or password fails here and not on the first statement. The scheme (`mysql://` or
/// `mariadb://`) only tells the driver how to read the URL.
#[cfg(feature = "mysql")]
async fn open_mysql_detected(url: &str, base: &Path) -> Result<Session, CliError> {
    let dialect = kiseri_mysql::connect_with(mysql_driver(url, base)?).await?;
    Ok(Session::new(dialect, crate::session::Engine::Mysql))
}

/// The driver builder for `url`, with the root certificate its `sslrootcert` names: `mysql_async`
/// has no URL parameter for one, so the CLI reads the file and hands it over. The host name is still
/// checked: `verify_identity=false` does not skip it with the locked `mysql_async`.
#[cfg(feature = "mysql")]
fn mysql_driver(url: &str, base: &Path) -> Result<kiseri_mysql::MysqlDriverBuilder, CliError> {
    let (roots, url) = crate::root_cert::take(url, base)?;
    let mut builder = kiseri_mysql::MysqlDriver::builder(&url);
    if let Some(roots) = roots {
        builder = builder.root_certificate(roots.pem);
    }
    Ok(builder)
}

#[cfg(not(feature = "mysql"))]
async fn open_mysql_detected(_: &str, _: &Path) -> Result<Session, CliError> {
    Err(missing_driver("MySQL", "mysql"))
}

/// Opens SQL Server. The pool connects on first use, so a wrong host or password fails the first
/// statement. TLS and its certificate trust come from the URL's parameters (`encrypt`,
/// `trust_server_certificate`); the driver builds inside the runtime that runs the command.
#[cfg(feature = "mssql")]
pub(crate) fn open_mssql(url: &str) -> Result<Session, CliError> {
    use kiseri_mssql::{MssqlDialect, MssqlDriver};
    let driver = MssqlDriver::connect(url)?;
    Ok(Session::new(MssqlDialect::new(driver), crate::session::Engine::Mssql))
}

#[cfg(not(feature = "mssql"))]
pub(crate) fn open_mssql(_: &str) -> Result<Session, CliError> {
    Err(missing_driver("SQL Server", "mssql"))
}

/// Opens ClickHouse. Nothing connects before the first statement, so a wrong host or password fails
/// there. The driver builds inside the runtime that runs the command.
#[cfg(feature = "clickhouse")]
pub(crate) fn open_clickhouse(url: &str) -> Result<Session, CliError> {
    use kiseri_clickhouse::{ClickhouseDialect, ClickhouseDriver};
    let driver = ClickhouseDriver::connect(url)?;
    if let Some(host) = crate::url::clear_text_password_host(url) {
        // `database:reset` opens the server three times; one warning is enough.
        static WARNED: std::sync::Once = std::sync::Once::new();
        WARNED.call_once(|| {
            let _ = io::Write::write_fmt(
                &mut io::stderr(),
                format_args!(
                    "warning: the password travels in clear text to {host}, because the URL is `clickhouse://`; use `clickhouses://` for TLS\n"
                ),
            );
        });
    }
    Ok(Session::new(ClickhouseDialect::new(driver), crate::session::Engine::Clickhouse))
}

#[cfg(not(feature = "clickhouse"))]
pub(crate) fn open_clickhouse(_: &str) -> Result<Session, CliError> {
    Err(missing_driver("ClickHouse", "clickhouse"))
}

#[cfg(feature = "sqlite")]
fn open_sqlite(path: Option<&Path>) -> Result<Session, CliError> {
    use kiseri_sqlite::{SqliteDialect, SqliteDriver};
    let driver = match path {
        Some(path) => SqliteDriver::open(path)?,
        None => SqliteDriver::in_memory()?,
    };
    Ok(Session::new(SqliteDialect::new(driver), crate::session::Engine::Sqlite))
}

#[cfg(not(feature = "sqlite"))]
fn open_sqlite(_: Option<&Path>) -> Result<Session, CliError> {
    Err(missing_driver("SQLite", "sqlite"))
}

/// Builds a driver on a runtime of its own on another thread. The one that runs the command is
/// already running, and a runtime cannot start inside another; the finished driver does not depend
/// on the runtime that built it.
#[cfg(any(feature = "turso", feature = "libsql"))]
fn built_off_runtime<F, Fut, T>(build: F) -> Result<T, CliError>
where
    F: FnOnce() -> Fut + Send,
    Fut: std::future::Future<Output = kiseri::Result<T>>,
    T: Send,
{
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| CliError::io("cannot start the async runtime", error))?;
                Ok(runtime.block_on(build())?)
            })
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

#[cfg(feature = "turso")]
fn open_turso(path: Option<&Path>) -> Result<Session, CliError> {
    use kiseri_turso::{SqliteDialect, TursoDriver};
    let driver = built_off_runtime(|| async {
        match path {
            Some(path) => TursoDriver::open(path).await,
            None => TursoDriver::in_memory().await,
        }
    })?;
    Ok(Session::new(SqliteDialect::new(driver), crate::session::Engine::Sqlite))
}

#[cfg(not(feature = "turso"))]
fn open_turso(_: Option<&Path>) -> Result<Session, CliError> {
    Err(missing_driver("Turso", "turso"))
}

/// How long to wait for a DuckDB file this process closed a moment ago: a driver releases its file
/// when its worker thread ends, a little after the driver is dropped.
#[cfg(feature = "duckdb")]
const DUCKDB_REOPEN_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

#[cfg(feature = "duckdb")]
pub(crate) fn open_duckdb(path: Option<&Path>) -> Result<Session, CliError> {
    use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};
    let start = std::time::Instant::now();
    let driver = loop {
        let opened = match path {
            Some(path) => DuckdbDriver::open(path),
            None => DuckdbDriver::open_in_memory(),
        };
        match opened {
            // `database:reset` drops, creates, and migrates one file in one process, and each step
            // opens it while the step before is still closing it.
            Err(kiseri::Error::Driver(error))
                if start.elapsed() < DUCKDB_REOPEN_WAIT
                    && error
                        .downcast_ref::<io::Error>()
                        .is_some_and(|error| error.kind() == io::ErrorKind::AlreadyExists) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            other => break other?,
        }
    };
    Ok(Session::new(DuckdbDialect::new(driver), crate::session::Engine::Duckdb))
}

#[cfg(not(feature = "duckdb"))]
pub(crate) fn open_duckdb(_: Option<&Path>) -> Result<Session, CliError> {
    Err(missing_driver("DuckDB", "duckdb"))
}

/// Opens a libSQL server. Only `http://` works: `libsql://` and `https://` need a TLS connector,
/// which this build does not carry, so they are refused before anything connects.
#[cfg(feature = "libsql")]
fn open_libsql(url: &str, token: Option<&str>) -> Result<Session, CliError> {
    use std::io::Write as _;

    use kiseri_libsql::{LibsqlDialect, LibsqlDriver};

    use crate::url::LibsqlAddress;
    let address = LibsqlAddress::parse(url);
    if address.tls {
        return Err(CliError::config(
            "`libsql://` and `https://` URLs need TLS, which this build of kiseri-cli does not carry yet; use an `http://` URL, such as a local `sqld` or a proxy in front of the database",
        ));
    }
    if address.sends_token_in_clear(token.is_some()) {
        let _ = writeln!(
            io::stderr(),
            "warning: the auth token travels in clear text to {}, because the URL is `http://`",
            address.host
        );
    }
    let driver = built_off_runtime(|| LibsqlDriver::builder(url).auth_token(token.unwrap_or_default()).build())?;
    Ok(Session::new(LibsqlDialect::new(driver), crate::session::Engine::Sqlite))
}

#[cfg(not(feature = "libsql"))]
fn open_libsql(_: &str, _: Option<&str>) -> Result<Session, CliError> {
    Err(missing_driver("libSQL", "libsql"))
}

#[cfg(any(
    not(feature = "clickhouse"),
    not(feature = "mssql"),
    not(feature = "mysql"),
    not(feature = "postgres"),
    not(feature = "sqlite"),
    not(feature = "turso"),
    not(feature = "libsql"),
    not(feature = "duckdb")
))]
pub(crate) fn missing_driver(name: &str, feature: &str) -> CliError {
    CliError::config(format!(
        "this URL needs the {name} driver, which this build leaves out; enable the `{feature}` feature of kiseri-cli"
    ))
}

#[cfg(test)]
mod tests;
