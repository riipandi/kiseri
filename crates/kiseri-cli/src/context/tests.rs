use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

/// A directory under the system temp dir that this test created and removes.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "kiseri-cli-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(fs::canonicalize(dir).unwrap())
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn dir(&self, relative: &str) -> PathBuf {
        let path = self.0.join(relative);
        fs::create_dir_all(&path).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `Context::connect` on a runtime of its own, for the tests that are not async.
trait ConnectBlocking {
    fn connect_blocking(&self) -> Result<Kiseri, CliError>;
}

impl ConnectBlocking for Context {
    fn connect_blocking(&self) -> Result<Kiseri, CliError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(self.connect())
    }
}

fn env(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

fn resolve(cwd: &Path, global: &GlobalArgs, pairs: &[(&str, &str)]) -> Result<Context, CliError> {
    Context::resolve_in(cwd, global, env(pairs), true)
}

fn ok(cwd: &Path, pairs: &[(&str, &str)]) -> Context {
    resolve(cwd, &GlobalArgs::default(), pairs).unwrap()
}

fn error(result: Result<Context, CliError>) -> String {
    result.unwrap_err().to_string()
}

#[test]
fn finds_the_nearest_config_walking_up() {
    let root = Scratch::new("walk");
    let outer = root.write("kiseri.toml", "");
    let inner = root.write("apps/hogwarts/kiseri.toml", "");
    let deep = root.dir("apps/hogwarts/src/spells");
    let sibling = root.dir("apps/azkaban");

    assert_eq!(ok(&deep, &[]).config_file(), Some(inner.as_path()));
    assert_eq!(ok(&deep, &[]).config_dir(), inner.parent().unwrap());
    assert_eq!(ok(&sibling, &[]).config_file(), Some(outer.as_path()));
}

#[test]
fn without_a_config_the_defaults_apply_in_the_working_directory() {
    let root = Scratch::new("none");
    let context = ok(&root.0, &[]);
    assert_eq!(context.config_file(), None);
    assert_eq!(context.config_dir(), root.0);
    assert_eq!(context.migrations_dir(), root.0.join("migrations"));
    assert_eq!(context.seeds_dir(), root.0.join("seeds"));
    assert_eq!(context.migration_table(), "kiseri_migration");
    assert_eq!(context.naming(), Naming::Sequential);
    assert!(!context.allow_unordered());
    assert_eq!(context.runner(), None);
}

#[test]
fn dir_moves_the_working_directory_before_discovery() {
    let root = Scratch::new("dir-moves");
    let config = root.write("apps/hogwarts/kiseri.toml", "");
    let elsewhere = Scratch::new("elsewhere");
    let absolute = GlobalArgs {
        dir: Some(root.0.join("apps/hogwarts/src")),
        ..GlobalArgs::default()
    };
    root.dir("apps/hogwarts/src");
    let context = resolve(&elsewhere.0, &absolute, &[]).unwrap();
    assert_eq!(context.config_file(), Some(config.as_path()));
    assert_eq!(context.working_dir(), root.0.join("apps/hogwarts/src"));

    let relative = GlobalArgs {
        dir: Some("hogwarts".into()),
        ..GlobalArgs::default()
    };
    assert_eq!(
        resolve(&root.0.join("apps"), &relative, &[]).unwrap().config_file(),
        Some(config.as_path())
    );
}

#[test]
fn dir_rejects_a_missing_directory_and_a_file() {
    let root = Scratch::new("dir-bad");
    let file = root.write("kiseri.toml", "");
    for (directory, message) in [
        (root.0.join("nowhere"), "cannot use the directory"),
        (file, "is not a directory"),
    ] {
        let global = GlobalArgs {
            dir: Some(directory),
            ..GlobalArgs::default()
        };
        assert!(error(resolve(&root.0, &global, &[])).contains(message));
    }
}

#[test]
fn dash_c_names_the_config_and_its_folder_anchors_the_paths() {
    let root = Scratch::new("dash-c");
    let config = root.write("configs/prod.toml", "[migrations]\ndir = \"db/migrations\"\n");
    root.write("kiseri.toml", "[migrations]\ndir = \"wrong\"\n");
    let global = GlobalArgs {
        config: Some("configs/prod.toml".into()),
        ..GlobalArgs::default()
    };

    let context = resolve(&root.0, &global, &[]).unwrap();
    assert_eq!(context.config_file(), Some(config.as_path()));
    assert_eq!(context.config_dir(), root.0.join("configs"));
    assert_eq!(context.migrations_dir(), root.0.join("configs/db/migrations"));

    let with_directory = GlobalArgs {
        dir: Some(root.0.join("configs")),
        config: Some("prod.toml".into()),
        ..GlobalArgs::default()
    };
    assert_eq!(
        resolve(&root.0, &with_directory, &[]).unwrap().config_file(),
        Some(config.as_path())
    );
}

#[test]
fn dash_c_with_a_missing_file_is_an_error() {
    let root = Scratch::new("dash-c-missing");
    let global = GlobalArgs {
        config: Some("absent.toml".into()),
        ..GlobalArgs::default()
    };
    assert!(error(resolve(&root.0, &global, &[])).contains("cannot use the config file"));
}

#[test]
fn paths_resolve_against_the_config_directory_not_the_working_directory() {
    let root = Scratch::new("anchor");
    root.write(
        "kiseri.toml",
        "[migrations]\ndir = \"db/migrate\"\n[seeds]\ndir = \"db/seeds\"\n",
    );
    let deep = root.dir("src/deep");
    let context = ok(&deep, &[]);
    assert_eq!(context.migrations_dir(), root.0.join("db/migrate"));
    assert_eq!(context.seeds_dir(), root.0.join("db/seeds"));
}

#[test]
fn a_migrations_or_seeds_folder_that_leaves_the_project_is_an_error() {
    let root = Scratch::new("outside");
    root.write("kiseri.toml", "[migrations]\ndir = \"../outside\"\n");
    let message = error(resolve(&root.0, &GlobalArgs::default(), &[]));
    assert!(message.contains("leaves the project"), "{message}");

    root.write("kiseri.toml", "[seeds]\ndir = \"/srv/seeds\"\n");
    let message = error(resolve(&root.0, &GlobalArgs::default(), &[]));
    assert!(message.contains("leaves the project"), "{message}");
}

#[cfg(unix)]
#[test]
fn a_symlink_migrations_folder_is_an_error() {
    let root = Scratch::new("symlink-dir");
    root.write("kiseri.toml", "");
    let target = root.dir("real-migrations");
    std::os::unix::fs::symlink(&target, root.0.join("migrations")).unwrap();
    let message = error(resolve(&root.0, &GlobalArgs::default(), &[]));
    assert!(message.contains("symlink"), "{message}");
}

#[test]
fn every_key_is_read() {
    let root = Scratch::new("keys");
    root.write(
        "kiseri.toml",
        "[migrations]\ntable = \"spell_log\"\nnaming = \"timestamp\"\nallow_unordered = true\nrunner = \"cargo run -p hogwarts-api --bin migrate --\"\n",
    );
    let context = ok(&root.0, &[]);
    assert_eq!(context.migration_table(), "spell_log");
    assert_eq!(context.naming(), Naming::Timestamp);
    assert!(context.allow_unordered());
    assert_eq!(
        context.runner(),
        Some(&["cargo", "run", "-p", "hogwarts-api", "--bin", "migrate", "--"].map(String::from)[..])
    );
}

#[test]
fn an_unknown_key_fails_and_names_the_file_and_line() {
    let root = Scratch::new("typo");
    root.write("kiseri.toml", "[migrations]\ndirr = \"x\"\n");
    let shown = error(resolve(&root.0, &GlobalArgs::default(), &[]));
    assert!(
        shown.contains("kiseri.toml")
            && shown.contains("line 2")
            && shown.contains("unknown field")
            && !shown.contains("dirr"),
        "{shown}"
    );
}

fn which(context: &Context) -> Target {
    context.target().unwrap()
}

#[test]
fn the_url_comes_from_the_flag_then_the_config_then_the_process_then_dotenv() {
    let root = Scratch::new("precedence");
    root.write("kiseri.toml", "database_url = \"sqlite:from_config.db\"\n");
    root.write(".env", "DATABASE_URL=sqlite:from_dotenv.db\n");
    let process = [("DATABASE_URL", "sqlite:from_process.db")];
    let flag = GlobalArgs {
        database_url: Some("sqlite:from_flag.db".into()),
        ..GlobalArgs::default()
    };
    let file = |name: &str| Target::SqliteFile(root.0.join(name));

    assert_eq!(which(&resolve(&root.0, &flag, &process).unwrap()), file("from_flag.db"));
    assert_eq!(which(&ok(&root.0, &process)), file("from_config.db"));

    fs::write(root.0.join("kiseri.toml"), "").unwrap();
    assert_eq!(which(&ok(&root.0, &process)), file("from_process.db"));
    assert_eq!(which(&ok(&root.0, &[])), file("from_dotenv.db"));
}

#[test]
fn a_missing_url_says_where_to_set_one() {
    let root = Scratch::new("no-url");
    let shown = ok(&root.0, &[]).target().unwrap_err().to_string();
    assert!(shown.contains("--database-url") && shown.contains("DATABASE_URL"), "{shown}");
}

#[test]
fn dollar_brace_reads_the_process_then_dotenv() {
    let root = Scratch::new("expand");
    root.write(
        "kiseri.toml",
        "database_url = \"postgres://${DB_USER}:${DB_PASS}@db.example.com/${DB_NAME}\"\n",
    );
    root.write(".env", "DB_USER=dotenv_user\nDB_PASS=wand\nDB_NAME=hogwarts\n");
    let context = ok(&root.0, &[("DB_USER", "harry")]);
    assert_eq!(
        which(&context),
        Target::Postgres("postgres://harry:wand@db.example.com/hogwarts".into())
    );
}

#[test]
fn an_unset_variable_is_an_error_naming_it_only_when_the_value_is_used() {
    let root = Scratch::new("unset");
    root.write(
        "kiseri.toml",
        "database_url = \"${HOGWARTS_URL}\"\n[migrations]\ndir = \"${HOGWARTS_DIR}\"\n",
    );
    assert!(error(resolve(&root.0, &GlobalArgs::default(), &[])).contains("HOGWARTS_DIR"));

    let context = ok(&root.0, &[("HOGWARTS_DIR", "m")]);
    assert_eq!(context.migrations_dir(), root.0.join("m"));
    let shown = context.target().unwrap_err().to_string();
    assert!(shown.contains("HOGWARTS_URL") && shown.contains("database_url"), "{shown}");

    let flag = GlobalArgs {
        database_url: Some("sqlite::memory:".into()),
        ..GlobalArgs::default()
    };
    assert_eq!(
        which(&resolve(&root.0, &flag, &[("HOGWARTS_DIR", "m")]).unwrap()),
        Target::SqliteMemory
    );
}

#[test]
fn a_lone_dollar_stays_and_a_broken_reference_is_an_error_without_its_text() {
    let env = Env {
        process: env(&[("A", "1")]),
        dotenv: HashMap::new(),
        file_wins: false,
    };
    assert_eq!(env.expand("k", "pa$$w${A}rd$").unwrap(), "pa$$w1rd$");
    for broken in ["${A", "${}", "${A B}", "${a-b}"] {
        let shown = env.expand("database_url", broken).unwrap_err().to_string();
        assert!(shown.contains("database_url") && !shown.contains(broken), "{shown}");
    }
}

#[test]
fn dotenv_is_read_beside_the_config_not_the_working_directory() {
    let root = Scratch::new("dotenv-beside");
    root.write("kiseri.toml", "");
    root.write(".env", "DATABASE_URL=sqlite:beside.db\n");
    let deep = root.dir("src");
    root.write("src/.env", "DATABASE_URL=sqlite:deep.db\n");
    assert_eq!(which(&ok(&deep, &[])), Target::SqliteFile(root.0.join("beside.db")));
}

#[test]
fn without_a_config_dotenv_is_read_from_the_working_directory() {
    let root = Scratch::new("dotenv-cwd");
    root.write(".env", "DATABASE_URL=sqlite::memory:\n");
    assert_eq!(which(&ok(&root.0, &[])), Target::SqliteMemory);
}

#[test]
fn a_malformed_dotenv_names_the_file_and_line_but_not_the_value() {
    let root = Scratch::new("dotenv-bad");
    root.write(".env", "OK=1\nDATABASE_URL=\"postgres://harry:horcrux@localhost/hogwarts\n");
    let shown = error(resolve(&root.0, &GlobalArgs::default(), &[]));
    assert!(shown.contains(".env") && shown.contains("line 2"), "{shown}");
    assert!(!shown.contains("horcrux"));
}

#[test]
fn bare_reads_no_config_and_no_dotenv() {
    let root = Scratch::new("bare");
    root.write("kiseri.toml", "this is not toml");
    root.write(".env", "not a pair");
    let context = Context::resolve_in(&root.0, &GlobalArgs::default(), HashMap::new(), false).unwrap();
    assert_eq!(context.config_file(), None);
    assert_eq!(context.working_dir(), root.0);
}

#[test]
fn debug_masks_the_url_and_hides_the_environment() {
    let root = Scratch::new("debug");
    root.write(
        "kiseri.toml",
        "database_url = \"postgres://harry:horcrux@db.example.com/hogwarts\"\n",
    );
    let shown = format!("{:?}", ok(&root.0, &[("SECRET_TOKEN", "nox")]));
    assert!(
        !shown.contains("horcrux") && !shown.contains("nox") && !shown.contains("SECRET_TOKEN"),
        "{shown}"
    );
    assert!(shown.contains("harry:***@db.example.com"));
}

#[cfg(feature = "sqlite")]
#[test]
fn connect_opens_sqlite_in_memory_and_creates_a_relative_file_beside_the_config() {
    let root = Scratch::new("connect-sqlite");
    root.write("kiseri.toml", "database_url = \"sqlite:wizards.db\"\n");
    let deep = root.dir("src");
    ok(&deep, &[]).connect_blocking().unwrap();
    assert!(root.0.join("wizards.db").is_file());

    let flag = GlobalArgs {
        database_url: Some("sqlite::memory:".into()),
        ..GlobalArgs::default()
    };
    resolve(&root.0, &flag, &[]).unwrap().connect_blocking().unwrap();
}

fn libsql_context(root: &Scratch, url: &str, process: &[(&str, &str)]) -> Context {
    let flag = GlobalArgs {
        database_url: Some(url.into()),
        ..GlobalArgs::default()
    };
    resolve(&root.0, &flag, process).unwrap()
}

#[test]
fn a_libsql_token_comes_from_the_url_then_the_process_then_dotenv() {
    let root = Scratch::new("libsql-token");
    root.write(".env", "TURSO_AUTH_TOKEN=from_dotenv\n");
    let url = "http://127.0.0.1:8080";
    let process = [("TURSO_AUTH_TOKEN", "from_process")];
    let in_url = crate::url::Token::from("from_url");

    assert_eq!(
        libsql_context(&root, url, &process)
            .libsql_token(url, Some(&in_url))
            .unwrap(),
        Some("from_url")
    );
    assert_eq!(
        libsql_context(&root, url, &process).libsql_token(url, None).unwrap(),
        Some("from_process")
    );
    assert_eq!(
        libsql_context(&root, url, &[]).libsql_token(url, None).unwrap(),
        Some("from_dotenv")
    );
    let bare = Scratch::new("libsql-no-token");
    assert_eq!(libsql_context(&bare, url, &[]).libsql_token(url, None).unwrap(), None);
    assert_eq!(
        libsql_context(&bare, url, &[("TURSO_AUTH_TOKEN", "")])
            .libsql_token(url, None)
            .unwrap(),
        None
    );
}

#[test]
fn the_ambient_libsql_token_goes_only_to_a_local_host_or_over_tls() {
    let root = Scratch::new("libsql-ambient");
    let process = [("TURSO_AUTH_TOKEN", "Horcrux")];
    for url in [
        "http://localhost:8080",
        "http://hogwarts.localhost:8080",
        "http://127.0.0.1:8080",
        "http://[::1]:8080",
        "libsql://hogwarts-harry.turso.io",
        "https://hogwarts.example.com",
    ] {
        let context = libsql_context(&root, url, &process);
        assert_eq!(context.libsql_token(url, None).unwrap(), Some("Horcrux"), "{url}");
    }
    let remote = "http://db.example.com:8080";
    let shown = libsql_context(&root, remote, &process)
        .libsql_token(remote, None)
        .unwrap_err()
        .to_string();
    assert!(
        shown.contains("refusing") && shown.contains("db.example.com") && shown.contains("?authToken="),
        "{shown}"
    );
    assert!(!shown.contains("Horcrux"), "{shown}");
    // No ambient token, nothing to refuse.
    assert_eq!(libsql_context(&root, remote, &[]).libsql_token(remote, None).unwrap(), None);
    // A token written in the URL is the owner's choice.
    let in_url = crate::url::Token::from("Horcrux");
    assert_eq!(
        libsql_context(&root, remote, &process)
            .libsql_token(remote, Some(&in_url))
            .unwrap(),
        Some("Horcrux")
    );
}

#[test]
fn the_debug_output_of_a_context_hides_a_libsql_token() {
    let root = Scratch::new("libsql-debug");
    let context = libsql_context(&root, "http://127.0.0.1:8080?authToken=Horcrux", &[]);
    assert!(!format!("{context:?}").contains("Horcrux"));
    let shown = format!("{:?}", context.target().unwrap());
    assert!(!shown.contains("Horcrux"), "{shown}");
}

#[cfg(feature = "turso")]
#[test]
fn connect_opens_turso_in_memory_and_creates_a_relative_file_beside_the_config() {
    let root = Scratch::new("connect-turso");
    root.write("kiseri.toml", "database_url = \"turso:wizards.db\"\n");
    let deep = root.dir("src");
    ok(&deep, &[]).connect_blocking().unwrap();
    assert!(root.0.join("wizards.db").is_file());
    libsql_context(&root, "turso::memory:", &[]).connect_blocking().unwrap();
}

#[cfg(not(feature = "turso"))]
#[test]
fn a_compiled_out_turso_driver_names_its_feature() {
    let root = Scratch::new("no-turso");
    let shown = libsql_context(&root, "turso::memory:", &[])
        .connect_blocking()
        .err()
        .unwrap()
        .to_string();
    assert!(shown.contains("`turso` feature"), "{shown}");
}

#[cfg(feature = "duckdb")]
#[test]
fn connect_opens_duckdb_in_memory_and_creates_a_relative_file_beside_the_config() {
    let root = Scratch::new("connect-duckdb");
    root.write("kiseri.toml", "database_url = \"duckdb:wizards.db\"\n");
    let deep = root.dir("src");
    ok(&deep, &[]).connect_blocking().unwrap();
    assert!(root.0.join("wizards.db").is_file());
    libsql_context(&root, "duckdb::memory:", &[])
        .connect_blocking()
        .unwrap();
}

#[cfg(not(feature = "duckdb"))]
#[test]
fn a_compiled_out_duckdb_driver_names_its_feature() {
    let root = Scratch::new("no-duckdb");
    let shown = libsql_context(&root, "duckdb::memory:", &[])
        .connect_blocking()
        .err()
        .unwrap()
        .to_string();
    assert!(shown.contains("`duckdb` feature"), "{shown}");
}

#[cfg(feature = "libsql")]
#[test]
fn connect_builds_a_libsql_pool_without_reaching_the_server_and_refuses_tls_urls() {
    let root = Scratch::new("connect-libsql");
    libsql_context(&root, "http://127.0.0.1:1?authToken=Horcrux", &[])
        .connect_blocking()
        .unwrap();
    for url in [
        "libsql://hogwarts.turso.io?authToken=Horcrux",
        "https://hogwarts.example.com",
    ] {
        let shown = libsql_context(&root, url, &[])
            .connect_blocking()
            .err()
            .unwrap()
            .to_string();
        assert!(shown.contains("need TLS") && !shown.contains("Horcrux"), "{shown}");
    }
    let shown = libsql_context(&root, "http://db.example.com:8080", &[("TURSO_AUTH_TOKEN", "Horcrux")])
        .connect_blocking()
        .err()
        .unwrap()
        .to_string();
    assert!(shown.contains("refusing") && !shown.contains("Horcrux"), "{shown}");
}

#[cfg(not(feature = "libsql"))]
#[test]
fn a_compiled_out_libsql_driver_names_its_feature() {
    let root = Scratch::new("no-libsql");
    let shown = libsql_context(&root, "http://127.0.0.1:8080", &[])
        .connect_blocking()
        .err()
        .unwrap()
        .to_string();
    assert!(shown.contains("`libsql` feature"), "{shown}");
}

#[cfg(feature = "postgres")]
#[test]
fn connect_builds_a_postgres_pool_without_reaching_the_server() {
    let root = Scratch::new("connect-postgres");
    let flag = GlobalArgs {
        database_url: Some("postgres://harry:wand@db.example.com/hogwarts".into()),
        ..GlobalArgs::default()
    };
    resolve(&root.0, &flag, &[]).unwrap().connect_blocking().unwrap();
}

#[cfg(feature = "mysql")]
#[test]
fn a_mysql_or_mariadb_url_fails_at_connect_and_never_shows_its_password() {
    let root = Scratch::new("connect-mysql");
    for scheme in ["mysql", "mariadb"] {
        let flag = GlobalArgs {
            database_url: Some(format!("{scheme}://harry:SECRETPW@127.0.0.1:1/hogwarts")),
            ..GlobalArgs::default()
        };
        let shown = resolve(&root.0, &flag, &[])
            .unwrap()
            .connect_blocking()
            .err()
            .expect("nothing listens on port 1")
            .to_string();
        assert!(!shown.contains("SECRETPW"), "{shown}");
    }
}

#[cfg(feature = "mysql")]
#[test]
fn a_mysql_url_parameter_error_never_shows_the_value() {
    let root = Scratch::new("connect-mysql-param");
    for url in [
        "mysql://harry:wand@127.0.0.1:1/hogwarts?require_ssl=SECRETPW",
        "mysql://harry:wand@127.0.0.1:1/hogwarts?verify_identity=SECRETPW",
        "mariadb://harry:wand@127.0.0.1:1/hogwarts?require_ssl=SECRETPW",
    ] {
        let flag = GlobalArgs {
            database_url: Some(url.into()),
            ..GlobalArgs::default()
        };
        let shown = resolve(&root.0, &flag, &[])
            .unwrap()
            .connect_blocking()
            .err()
            .expect("the URL parameter does not parse")
            .to_string();
        assert!(!shown.contains("SECRETPW") && !shown.contains("wand"), "{shown}");
    }
}

#[cfg(not(feature = "postgres"))]
#[test]
fn a_compiled_out_postgres_driver_names_its_feature() {
    let root = Scratch::new("no-postgres");
    let flag = GlobalArgs {
        database_url: Some("postgres://harry@localhost/hogwarts".into()),
        ..GlobalArgs::default()
    };
    let shown = resolve(&root.0, &flag, &[])
        .unwrap()
        .connect_blocking()
        .err()
        .unwrap()
        .to_string();
    assert!(shown.contains("`postgres` feature"), "{shown}");
}

#[cfg(not(feature = "sqlite"))]
#[test]
fn a_compiled_out_sqlite_driver_names_its_feature() {
    let root = Scratch::new("no-sqlite");
    let flag = GlobalArgs {
        database_url: Some("sqlite::memory:".into()),
        ..GlobalArgs::default()
    };
    let shown = resolve(&root.0, &flag, &[])
        .unwrap()
        .connect_blocking()
        .err()
        .unwrap()
        .to_string();
    assert!(shown.contains("`sqlite` feature"), "{shown}");
}

fn with_env_file(file: &str) -> GlobalArgs {
    GlobalArgs {
        env_file: Some(file.into()),
        ..GlobalArgs::default()
    }
}

#[test]
fn an_env_file_replaces_the_dotenv_and_wins_over_the_process() {
    let root = Scratch::new("env-file");
    root.write("kiseri.toml", "");
    root.write(".env", "DATABASE_URL=sqlite:from_dotenv.db\n");
    root.write("staging.env", "DATABASE_URL=sqlite:from_file.db\n");
    let process = [("DATABASE_URL", "sqlite:from_process.db")];
    let file = |name: &str| Target::SqliteFile(root.0.join(name));

    let context = resolve(&root.0, &with_env_file("staging.env"), &process).unwrap();
    assert_eq!(which(&context), file("from_file.db"));

    // A name the file lacks falls back to the process; the default `.env` is not read at all.
    root.write("staging.env", "OTHER=1\n");
    let context = resolve(&root.0, &with_env_file("staging.env"), &process).unwrap();
    assert_eq!(which(&context), file("from_process.db"));
    let context = resolve(&root.0, &with_env_file("staging.env"), &[]).unwrap();
    assert!(context.target().is_err());
}

#[test]
fn without_an_env_file_the_process_still_wins_over_the_dotenv() {
    let root = Scratch::new("env-file-absent");
    root.write(".env", "DATABASE_URL=sqlite:from_dotenv.db\n");
    let process = [("DATABASE_URL", "sqlite:from_process.db")];
    assert_eq!(
        which(&ok(&root.0, &process)),
        Target::SqliteFile(root.0.join("from_process.db"))
    );
}

#[test]
fn an_env_file_feeds_the_config_expansion_with_the_same_precedence() {
    let root = Scratch::new("env-file-expand");
    root.write("kiseri.toml", "[migrations]\ndir = \"${ROOMS}\"\n");
    root.write("staging.env", "ROOMS=from_file\n");
    root.write(".env", "ROOMS=from_dotenv\n");
    let process = [("ROOMS", "from_process")];
    let named = resolve(&root.0, &with_env_file("staging.env"), &process).unwrap();
    assert_eq!(named.migrations_dir(), root.0.join("from_file"));
    assert_eq!(ok(&root.0, &process).migrations_dir(), root.0.join("from_process"));
    assert_eq!(ok(&root.0, &[]).migrations_dir(), root.0.join("from_dotenv"));
}

#[test]
fn the_flag_and_the_config_still_beat_an_env_file() {
    let root = Scratch::new("env-file-flag");
    root.write("kiseri.toml", "database_url = \"sqlite:from_config.db\"\n");
    root.write("staging.env", "DATABASE_URL=sqlite:from_file.db\n");
    let context = resolve(&root.0, &with_env_file("staging.env"), &[]).unwrap();
    assert_eq!(which(&context), Target::SqliteFile(root.0.join("from_config.db")));
    let flag = GlobalArgs {
        database_url: Some("sqlite:from_flag.db".into()),
        ..with_env_file("staging.env")
    };
    let context = resolve(&root.0, &flag, &[]).unwrap();
    assert_eq!(which(&context), Target::SqliteFile(root.0.join("from_flag.db")));
}

#[test]
fn a_missing_env_file_is_an_error_that_names_it() {
    let root = Scratch::new("env-file-missing");
    let shown = error(resolve(&root.0, &with_env_file("absent.env"), &[]));
    assert!(
        shown.contains("cannot read the env file") && shown.contains("absent.env"),
        "{shown}"
    );
    // The default `.env` stays optional.
    assert!(resolve(&root.0, &GlobalArgs::default(), &[]).is_ok());
}

#[test]
fn a_malformed_env_file_names_the_file_and_line_but_not_the_value() {
    let root = Scratch::new("env-file-bad");
    root.write(
        "staging.env",
        "OK=1\nDATABASE_URL=\"postgres://harry:horcrux@localhost/hogwarts\n",
    );
    let shown = error(resolve(&root.0, &with_env_file("staging.env"), &[]));
    assert!(shown.contains("staging.env") && shown.contains("line 2"), "{shown}");
    assert!(!shown.contains("horcrux"));
}

#[test]
fn a_relative_env_file_resolves_against_the_directory_dir_names() {
    let root = Scratch::new("env-file-dir");
    root.write("apps/hogwarts/kiseri.toml", "");
    root.write("apps/hogwarts/staging.env", "DATABASE_URL=sqlite:from_file.db\n");
    root.write("staging.env", "DATABASE_URL=sqlite:wrong.db\n");
    let global = GlobalArgs {
        dir: Some("apps/hogwarts".into()),
        ..with_env_file("staging.env")
    };
    let context = resolve(&root.0, &global, &[]).unwrap();
    assert_eq!(which(&context), Target::SqliteFile(root.0.join("apps/hogwarts/from_file.db")));
    assert_eq!(context.env_file(), Some(root.0.join("apps/hogwarts/staging.env").as_path()));
}

#[test]
fn bare_ignores_an_env_file() {
    let root = Scratch::new("env-file-bare");
    let context = Context::resolve_in(&root.0, &with_env_file("absent.env"), HashMap::new(), false).unwrap();
    assert_eq!(context.env_file(), None);
}
