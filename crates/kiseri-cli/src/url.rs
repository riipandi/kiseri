//! The database URL: which driver it names, and a form of it safe to print.

use std::path::{Path, PathBuf};

use crate::error::CliError;

const SCHEMES: &str = "postgres://, postgresql://, sqlite:<path>, sqlite://<path>, sqlite::memory:";

/// Where a database URL points.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Postgres(String),
    SqliteMemory,
    SqliteFile(PathBuf),
}

impl Target {
    /// Picks the driver from the scheme. A relative SQLite path resolves against `base`. An error
    /// shows the URL only through [`mask_url`].
    pub(crate) fn parse(url: &str, base: &Path) -> Result<Self, CliError> {
        let url = url.trim();
        if let Some(rest) = url.strip_prefix("sqlite:") {
            let path = rest.strip_prefix("//").unwrap_or(rest);
            return match path {
                "" => Err(CliError::config(
                    "the sqlite URL names no file; write sqlite:<path> or sqlite::memory:",
                )),
                ":memory:" => Ok(Self::SqliteMemory),
                path => Ok(Self::SqliteFile(base.join(path))),
            };
        }
        match url.split_once(':').map(|(scheme, _)| scheme) {
            Some("postgres" | "postgresql") if url.contains("://") => Ok(Self::Postgres(url.to_owned())),
            _ if url.contains("://") => Err(CliError::config(format!(
                "unsupported database URL `{}`; supported: {SCHEMES}",
                mask_url(url)
            ))),
            Some(scheme) if !scheme.contains(['=', ' ']) && !scheme.is_empty() => Err(CliError::config(format!(
                "unsupported database URL scheme `{scheme}`; supported: {SCHEMES}"
            ))),
            _ => Err(CliError::config(format!(
                "the database URL has no scheme; supported: {SCHEMES}"
            ))),
        }
    }
}

/// The parts of a Postgres URL the guard and the `database:` commands read: where it connects and
/// which database it names. It never keeps the password.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PostgresAddress {
    /// Every host of the URL, percent-decoded; a directory path is a Unix socket. Empty when the
    /// URL names none, which libpq reads as the local socket.
    pub(crate) hosts: Vec<String>,
    /// The `dbname` parameter, else the path, else the user, as libpq defaults the database to it.
    pub(crate) database: Option<String>,
}

impl PostgresAddress {
    pub(crate) fn parse(url: &str) -> Self {
        let rest = url.trim().split_once("://").map_or("", |(_, rest)| rest);
        let (authority, tail) = match rest.find(['/', '?', '#']) {
            Some(at) => rest.split_at(at),
            None => (rest, ""),
        };
        let tail = tail.split_once('#').map_or(tail, |(before, _)| before);
        let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
        let param = |name: &str| {
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find(|(key, _)| *key == name)
                .map(|(_, value)| percent_decode(value))
                .filter(|value| !value.is_empty())
        };
        let (userinfo, hostport) = authority.rsplit_once('@').unwrap_or(("", authority));
        let hosts = match param("host") {
            Some(hosts) => hosts.split(',').map(str::to_owned).collect(),
            None => hostport
                .split(',')
                .map(host_of)
                .filter(|host| !host.is_empty())
                .map(|host| percent_decode(&host))
                .collect(),
        };
        let user = param("user").or_else(|| {
            let user = userinfo.split_once(':').map_or(userinfo, |(user, _)| user);
            (!user.is_empty()).then(|| percent_decode(user))
        });
        let named = path
            .strip_prefix('/')
            .map(percent_decode)
            .filter(|name| !name.is_empty());
        Self {
            hosts,
            database: param("dbname").or(named).or(user),
        }
    }

    /// Whether every host is this machine: `localhost`, `127.0.0.1`, `::1`, or a socket directory;
    /// a URL with no host counts, since libpq then uses the local socket.
    pub(crate) fn is_local(&self) -> bool {
        self.hosts.iter().all(|host| {
            host.starts_with('/') || host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
        })
    }

    /// The hosts as text for a prompt.
    pub(crate) fn host_label(&self) -> String {
        if self.hosts.is_empty() {
            "the local socket".to_owned()
        } else {
            self.hosts.join(", ")
        }
    }
}

/// The URL of the `postgres` maintenance database on the same server: the path becomes `/postgres`
/// and a `dbname` parameter is dropped, so everything else (user, password, host, port, `sslmode`)
/// stays as written. `create database` and `drop database` run there, since a session cannot
/// drop the database it is connected to.
pub(crate) fn maintenance_url(url: &str) -> String {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (tail, fragment) = match tail.split_once('#') {
        Some((tail, fragment)) => (tail, Some(fragment)),
        None => (tail, None),
    };
    let query = tail
        .split_once('?')
        .map(|(_, query)| {
            query
                .split('&')
                .filter(|pair| !pair.starts_with("dbname="))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let query = query.join("&");
    let mut out = format!("{scheme}://{authority}/postgres");
    if !query.is_empty() {
        out.push('?');
        out.push_str(&query);
    }
    if let Some(fragment) = fragment {
        out.push('#');
        out.push_str(fragment);
    }
    out
}

/// The host of one `host[:port]` entry, without brackets or port.
fn host_of(entry: &str) -> String {
    if let Some(inner) = entry.strip_prefix('[') {
        return inner.split(']').next().unwrap_or_default().to_owned();
    }
    match entry.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => host.to_owned(),
        _ => entry.to_owned(),
    }
}

/// Decodes `%XX` escapes; a malformed escape stays as written.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = match (bytes[at], bytes.get(at + 1..at + 3)) {
            (b'%', Some(pair)) => std::str::from_utf8(pair)
                .ok()
                .and_then(|pair| u8::from_str_radix(pair, 16).ok()),
            _ => None,
        };
        match escaped {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `url` with the password of its userinfo, and any `password=` query value, replaced by `***`.
/// Text that is not a URL with `://` comes back as `<hidden>`, since it may be a key-value
/// connection string.
pub(crate) fn mask_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return if url.starts_with("sqlite:") {
            url.to_owned()
        } else {
            "<hidden>".to_owned()
        };
    };
    let (authority, tail) = match rest.find(['/', '?', '#']) {
        Some(at) => rest.split_at(at),
        None => (rest, ""),
    };
    let authority = match authority.rsplit_once('@') {
        Some((userinfo, host)) => match userinfo.split_once(':') {
            Some((user, _)) => format!("{user}:***@{host}"),
            None => authority.to_owned(),
        },
        None => authority.to_owned(),
    };
    format!("{scheme}://{authority}{}", mask_query(tail))
}

fn mask_query(tail: &str) -> String {
    let Some((path, query)) = tail.split_once('?') else {
        return tail.to_owned();
    };
    let (query, fragment) = match query.split_once('#') {
        Some((query, fragment)) => (query, Some(fragment)),
        None => (query, None),
    };
    let query = query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((key, _)) if key.eq_ignore_ascii_case("password") => format!("{key}=***"),
            _ => pair.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("&");
    match fragment {
        Some(fragment) => format!("{path}?{query}#{fragment}"),
        None => format!("{path}?{query}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> PathBuf {
        PathBuf::from("/srv/hogwarts")
    }

    fn message(url: &str) -> String {
        Target::parse(url, &base()).unwrap_err().to_string()
    }

    #[test]
    fn postgres_schemes_open_postgres() {
        for url in [
            "postgres://harry@localhost/hogwarts",
            "postgresql://harry:wand@db.example.com:5433/hogwarts?sslmode=disable",
        ] {
            assert_eq!(Target::parse(url, &base()).unwrap(), Target::Postgres(url.to_owned()));
        }
    }

    #[test]
    fn sqlite_forms_resolve_against_the_base() {
        assert_eq!(Target::parse("sqlite::memory:", &base()).unwrap(), Target::SqliteMemory);
        assert_eq!(Target::parse("sqlite://:memory:", &base()).unwrap(), Target::SqliteMemory);
        assert_eq!(
            Target::parse("sqlite:wizards.db", &base()).unwrap(),
            Target::SqliteFile("/srv/hogwarts/wizards.db".into())
        );
        assert_eq!(
            Target::parse("sqlite://data/wizards.db", &base()).unwrap(),
            Target::SqliteFile("/srv/hogwarts/data/wizards.db".into())
        );
        assert_eq!(
            Target::parse("sqlite:///var/db/wizards.db", &base()).unwrap(),
            Target::SqliteFile("/var/db/wizards.db".into())
        );
        assert_eq!(
            Target::parse("sqlite:/var/db/wizards.db", &base()).unwrap(),
            Target::SqliteFile("/var/db/wizards.db".into())
        );
    }

    #[test]
    fn an_empty_sqlite_path_is_an_error() {
        assert!(message("sqlite:").contains("names no file"));
        assert!(message("sqlite://").contains("names no file"));
    }

    #[test]
    fn an_unsupported_scheme_lists_the_supported_ones_and_masks_the_password() {
        let shown = message("mysql://snape:potions@db.example.com/hogwarts");
        assert!(shown.contains("mysql://snape:***@db.example.com/hogwarts"), "{shown}");
        assert!(!shown.contains("potions"));
        assert!(shown.contains("postgres://") && shown.contains("sqlite:"));
    }

    #[test]
    fn text_without_a_url_form_is_never_echoed() {
        let shown = message("host=db.example.com password=potions");
        assert!(!shown.contains("potions") && !shown.contains("db.example.com"), "{shown}");
        assert!(message("hogwarts").contains("no scheme"));
        assert!(message("").contains("no scheme"));
        assert!(message("redis:pass").contains("`redis`"));
    }

    #[test]
    fn masking_hides_the_password_everywhere_it_can_sit() {
        assert_eq!(
            mask_url("postgres://harry:wand@localhost/hogwarts"),
            "postgres://harry:***@localhost/hogwarts"
        );
        assert_eq!(
            mask_url("postgres://harry:p:a@ss@localhost:5432/hogwarts?sslmode=disable"),
            "postgres://harry:***@localhost:5432/hogwarts?sslmode=disable"
        );
        assert_eq!(
            mask_url("postgres://harry@localhost/hogwarts"),
            "postgres://harry@localhost/hogwarts"
        );
        assert_eq!(mask_url("postgres://localhost"), "postgres://localhost");
        assert_eq!(
            mask_url("postgres://localhost/hogwarts?user=harry&password=wand&x=1#top"),
            "postgres://localhost/hogwarts?user=harry&password=***&x=1#top"
        );
        assert_eq!(mask_url("sqlite:wizards.db"), "sqlite:wizards.db");
        assert_eq!(mask_url("host=db password=wand"), "<hidden>");
    }

    #[test]
    fn a_postgres_address_names_its_hosts_and_database() {
        let address = PostgresAddress::parse("postgres://harry:wand@db.example.com:5433/hogwarts?sslmode=disable");
        assert_eq!(address.hosts, ["db.example.com"]);
        assert_eq!(address.database.as_deref(), Some("hogwarts"));
        assert!(!address.is_local());

        let address = PostgresAddress::parse("postgres://[::1]:5432,localhost/gringotts%2Fvault");
        assert_eq!(address.hosts, ["::1", "localhost"]);
        assert_eq!(address.database.as_deref(), Some("gringotts/vault"));
        assert!(address.is_local());
    }

    #[test]
    fn a_postgres_address_defaults_like_libpq() {
        let address = PostgresAddress::parse("postgres://harry@/");
        assert!(address.hosts.is_empty() && address.is_local());
        assert_eq!(address.database.as_deref(), Some("harry"));
        assert_eq!(PostgresAddress::parse("postgres://localhost").database, None);
        assert_eq!(
            PostgresAddress::parse("postgres://localhost/hogwarts?dbname=azkaban")
                .database
                .as_deref(),
            Some("azkaban")
        );
    }

    #[test]
    fn the_host_parameter_and_a_socket_directory_count_as_local_or_remote_by_their_value() {
        let socket = PostgresAddress::parse("postgres://%2Fvar%2Frun%2Fpostgresql/hogwarts");
        assert_eq!(socket.hosts, ["/var/run/postgresql"]);
        assert!(socket.is_local());
        let moved = PostgresAddress::parse("postgres://localhost/hogwarts?host=db.example.com");
        assert_eq!(moved.hosts, ["db.example.com"]);
        assert!(!moved.is_local());
        assert!(!PostgresAddress::parse("postgres://localhost,db.example.com/x").is_local());
        assert!(PostgresAddress::parse("postgres://LOCALHOST/x").is_local());
        assert!(!PostgresAddress::parse("postgres://127.0.0.2/x").is_local());
    }

    #[test]
    fn percent_decoding_leaves_a_malformed_escape() {
        assert_eq!(percent_decode("a%2Fb%zz%4"), "a/b%zz%4");
    }

    #[test]
    fn the_maintenance_url_keeps_everything_but_the_database() {
        assert_eq!(
            maintenance_url("postgres://harry:wand@db.example.com:5433/hogwarts?sslmode=disable&dbname=azkaban"),
            "postgres://harry:wand@db.example.com:5433/postgres?sslmode=disable"
        );
        assert_eq!(maintenance_url("postgres://localhost"), "postgres://localhost/postgres");
        assert_eq!(
            maintenance_url("postgres://harry@localhost/hogwarts#top"),
            "postgres://harry@localhost/postgres#top"
        );
        assert_eq!(
            maintenance_url("postgres://harry@/hogwarts?host=/var/run/postgresql"),
            "postgres://harry@/postgres?host=/var/run/postgresql"
        );
    }
}
