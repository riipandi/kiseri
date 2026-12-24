//! The confirmation a destructive command asks for unless the database is local.

use std::io::{self, BufRead, IsTerminal, Write};

use crate::error::CliError;
use crate::url::{LibsqlAddress, MysqlAddress, PostgresAddress, Target};

/// Lets `action` run against `target`: at once for a local database (a SQLite, Turso, or DuckDB file, memory,
/// a Unix socket, `localhost`, `127.0.0.1`, `::1`; a MySQL, SQL Server, or ClickHouse URL has no socket form) or with `force`; otherwise the user must type the
/// database name (for a libSQL server, its host). A stdin that is not a terminal cannot answer, so without `force` it fails
/// before the command connects.
pub(crate) fn confirm(target: &Target, action: &str, force: bool) -> Result<(), CliError> {
    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    confirm_with(target, action, force, interactive, &mut stdin.lock(), &mut io::stderr())
}

fn confirm_with(
    target: &Target,
    action: &str,
    force: bool,
    interactive: bool,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<(), CliError> {
    let (host, database, local) = match target {
        Target::Postgres(url) => {
            let address = PostgresAddress::parse(url);
            (address.host_label(), address.database.clone(), address.is_local())
        }
        Target::Mysql(url) | Target::Mssql(url) | Target::Clickhouse(url) => {
            let address = MysqlAddress::parse(url);
            (address.host_label(), address.database.clone(), address.is_local())
        }
        // A libSQL URL names a server, not a database, so the host is what the user types.
        Target::Libsql { url, .. } => {
            let address = LibsqlAddress::parse(url);
            let host = if address.host.is_empty() {
                "an address Kiseri cannot read".to_owned()
            } else {
                address.host.clone()
            };
            (
                host,
                Some(address.host.clone()).filter(|host| !host.is_empty()),
                address.is_local(),
            )
        }
        _ => return Ok(()),
    };
    if force || local {
        return Ok(());
    }
    if !interactive {
        return Err(CliError::Refused(format!(
            "refusing to {action} on {host} without --force: the database is not local and there is no terminal to confirm on"
        )));
    }
    let Some(database) = database else {
        return Err(CliError::Refused(format!(
            "refusing to {action} on {host}: the URL names no database to confirm; pass --force"
        )));
    };
    let _ = write!(
        output,
        "About to {action} `{database}` on {host}.\nType the database name to continue: "
    );
    let _ = output.flush();
    let mut answer = String::new();
    input
        .read_line(&mut answer)
        .map_err(|error| CliError::io("cannot read the confirmation", error))?;
    if answer.trim() == database {
        Ok(())
    } else {
        Err(CliError::Refused("the name did not match; nothing was changed".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote() -> Target {
        Target::Postgres("postgres://harry:horcrux@db.example.com/hogwarts".to_owned())
    }

    fn ask(target: &Target, force: bool, interactive: bool, typed: &str) -> (Result<(), CliError>, String) {
        let mut shown = Vec::new();
        let result = confirm_with(target, "drop", force, interactive, &mut typed.as_bytes(), &mut shown);
        (result, String::from_utf8(shown).unwrap())
    }

    #[test]
    fn a_local_database_needs_no_confirmation() {
        for target in [
            Target::SqliteMemory,
            Target::SqliteFile("/tmp/hogwarts.db".into()),
            Target::TursoMemory,
            Target::TursoFile("/tmp/hogwarts.db".into()),
            Target::DuckdbMemory,
            Target::DuckdbFile("/tmp/hogwarts.duckdb".into()),
            Target::Postgres("postgres://harry@localhost/hogwarts".to_owned()),
            Target::Postgres("postgres://harry@127.0.0.1/hogwarts".to_owned()),
            Target::Postgres("postgres://harry@[::1]/hogwarts".to_owned()),
            Target::Postgres("postgres://%2Fvar%2Frun%2Fpostgresql/hogwarts".to_owned()),
            Target::Mysql("mysql://harry@localhost/hogwarts".to_owned()),
            Target::Mysql("mysql://harry:wand@127.0.0.1:3307/hogwarts".to_owned()),
            Target::Mysql("mysql://harry@[::1]/hogwarts".to_owned()),
        ] {
            let (result, shown) = ask(&target, false, false, "");
            assert!(result.is_ok() && shown.is_empty(), "{target:?}");
        }
    }

    #[test]
    fn a_remote_database_without_a_terminal_is_refused_without_force() {
        let (result, shown) = ask(&remote(), false, false, "hogwarts\n");
        let message = result.unwrap_err().to_string();
        assert!(message.contains("--force") && message.contains("db.example.com"), "{message}");
        assert!(!message.contains("horcrux") && shown.is_empty());
    }

    #[test]
    fn a_libsql_server_is_confirmed_by_its_host_and_never_shows_a_token() {
        for url in ["http://127.0.0.1:8080", "http://hogwarts.localhost:8080"] {
            let local = Target::Libsql {
                url: url.to_owned(),
                token: None,
            };
            assert!(ask(&local, false, false, "").0.is_ok(), "{url}");
        }
        let remote = Target::Libsql {
            url: "http://sqld.hogwarts.example.com:8080".to_owned(),
            token: Some(crate::url::Token::from("Horcrux")),
        };
        let (result, _) = ask(&remote, false, false, "");
        let message = result.unwrap_err().to_string();
        assert!(
            message.contains("sqld.hogwarts.example.com") && message.contains("--force"),
            "{message}"
        );
        let (result, shown) = ask(&remote, false, true, "sqld.hogwarts.example.com\n");
        assert!(result.is_ok() && !shown.contains("Horcrux"), "{shown}");
        assert!(ask(&remote, false, true, "azkaban\n").0.is_err());
        assert!(ask(&remote, true, false, "").0.is_ok());
    }

    #[test]
    fn a_remote_mysql_database_is_confirmed_by_name_and_never_shows_the_password() {
        let target = Target::Mysql("mysql://harry:horcrux@db.example.com:3306/hogwarts".to_owned());
        let (result, _) = ask(&target, false, false, "");
        let message = result.unwrap_err().to_string();
        assert!(message.contains("db.example.com") && message.contains("--force"), "{message}");
        assert!(!message.contains("horcrux"));
        let (result, shown) = ask(&target, false, true, "hogwarts\n");
        assert!(
            result.is_ok() && shown.contains("`hogwarts` on db.example.com") && !shown.contains("horcrux"),
            "{shown}"
        );
        assert!(ask(&target, false, true, "azkaban\n").0.is_err());
        // An `@` in the query does not make a remote host local.
        let tricky = Target::Mysql("mysql://harry@db.example.com/hogwarts?x=a@localhost".to_owned());
        assert!(ask(&tricky, false, false, "").0.is_err());
    }

    #[test]
    fn a_remote_sql_server_database_is_confirmed_by_name_and_a_local_one_is_not() {
        let target = Target::Mssql("mssql://harry:horcrux@db.example.com:1433/hogwarts".to_owned());
        let (result, _) = ask(&target, false, false, "");
        let message = result.unwrap_err().to_string();
        assert!(message.contains("db.example.com") && !message.contains("horcrux"), "{message}");
        let (result, shown) = ask(&target, false, true, "hogwarts\n");
        assert!(result.is_ok() && shown.contains("`hogwarts` on db.example.com"), "{shown}");
        for local in [
            "mssql://sa:horcrux@localhost/hogwarts",
            "mssql://sa:horcrux@[::1]:1433/hogwarts",
        ] {
            assert!(ask(&Target::Mssql(local.to_owned()), false, false, "").0.is_ok());
        }
    }

    #[test]
    fn a_remote_clickhouse_database_is_confirmed_by_name_and_a_local_one_is_not() {
        let target = Target::Clickhouse("clickhouses://harry:horcrux@db.example.com:8443/hogwarts".to_owned());
        let (result, _) = ask(&target, false, false, "");
        let message = result.unwrap_err().to_string();
        assert!(message.contains("db.example.com") && !message.contains("horcrux"), "{message}");
        let (result, shown) = ask(&target, false, true, "hogwarts\n");
        assert!(result.is_ok() && shown.contains("`hogwarts` on db.example.com"), "{shown}");
        for local in [
            "clickhouse://harry:horcrux@localhost/hogwarts",
            "clickhouse://harry:horcrux@[::1]:8123/hogwarts",
        ] {
            assert!(ask(&Target::Clickhouse(local.to_owned()), false, false, "").0.is_ok());
        }
    }

    #[test]
    fn force_skips_the_prompt() {
        let (result, shown) = ask(&remote(), true, false, "");
        assert!(result.is_ok() && shown.is_empty());
    }

    #[test]
    fn the_typed_name_must_match_the_database() {
        let (result, shown) = ask(&remote(), false, true, "hogwarts\n");
        assert!(result.is_ok());
        assert!(shown.contains("`hogwarts` on db.example.com"), "{shown}");
        assert!(!shown.contains("horcrux"));
        let (result, _) = ask(&remote(), false, true, "azkaban\n");
        assert!(result.unwrap_err().to_string().contains("did not match"));
        let (result, _) = ask(&remote(), false, true, "");
        assert!(result.is_err());
    }

    #[test]
    fn a_remote_url_that_names_no_database_cannot_be_confirmed() {
        let target = Target::Postgres("postgres://db.example.com".to_owned());
        assert!(ask(&target, false, true, "\n").0.is_err());
        assert!(ask(&target, true, true, "").0.is_ok());
    }
}
