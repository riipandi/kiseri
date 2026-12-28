//! The database URL: which driver it names, and a form of it safe to print.

use std::fmt;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use crate::error::CliError;

const SCHEMES: &str = "clickhouse://, clickhouses://, mssql://, mysql://, mariadb://, postgres://, postgresql://, sqlite:<path>, sqlite://<path>, sqlite::memory:, \
turso:<path>, turso://<path>, turso::memory:, duckdb:<path>, duckdb://<path>, duckdb::memory:, http://, https://, libsql://";

/// The query parameter that carries a libSQL auth token, as libSQL clients write it.
const TOKEN_PARAMETER: &str = "authToken";

/// Every query key a libSQL client reads a token from (`authToken` in the JavaScript client, the
/// older `jwt` of the Hrana URLs, and the snake-case spelling some tools write); each one is
/// taken out of the URL and masked like `authToken`.
const TOKEN_PARAMETERS: [&str; 3] = [TOKEN_PARAMETER, "auth_token", "jwt"];

fn is_token_key(key: &str) -> bool {
    let key = percent_decode(key);
    TOKEN_PARAMETERS.iter().any(|name| key.eq_ignore_ascii_case(name))
}

/// An auth token. It never prints: `Debug` shows `***`.
#[derive(PartialEq, Eq)]
pub(crate) struct Token(String);

impl Token {
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
impl From<&str> for Token {
    fn from(token: &str) -> Self {
        Self(token.to_owned())
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(***)")
    }
}

/// Where a database URL points.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Postgres(String),
    Mysql(String),
    Mssql(String),
    Clickhouse(String),
    SqliteMemory,
    SqliteFile(PathBuf),
    TursoMemory,
    TursoFile(PathBuf),
    DuckdbMemory,
    DuckdbFile(PathBuf),
    /// A remote libSQL server. `url` has the `authToken` parameter taken out, so it is safe to
    /// print; the token, when the URL carried one, is held apart.
    Libsql {
        url: String,
        token: Option<Token>,
    },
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
                path if names_token(path) => Err(file_url_with_token()),
                path => Ok(Self::SqliteFile(base.join(path))),
            };
        }
        if let Some(rest) = url.strip_prefix("turso:") {
            let path = rest.strip_prefix("//").unwrap_or(rest);
            return match path {
                "" => Err(CliError::config(
                    "the turso URL names no file; write turso:<path> or turso::memory:",
                )),
                ":memory:" => Ok(Self::TursoMemory),
                path if names_token(path) => Err(file_url_with_token()),
                path => Ok(Self::TursoFile(base.join(path))),
            };
        }
        if let Some(rest) = url.strip_prefix("duckdb:") {
            let path = rest.strip_prefix("//").unwrap_or(rest);
            return match path {
                "" => Err(CliError::config(
                    "the duckdb URL names no file; write duckdb:<path> or duckdb::memory:",
                )),
                ":memory:" => Ok(Self::DuckdbMemory),
                path if names_token(path) => Err(file_url_with_token()),
                path => Ok(Self::DuckdbFile(base.join(path))),
            };
        }
        match url.split_once(':').map(|(scheme, _)| scheme) {
            Some(scheme)
                if (scheme.eq_ignore_ascii_case("mysql") || scheme.eq_ignore_ascii_case("mariadb"))
                    && url.contains("://") =>
            {
                Ok(Self::Mysql(url.to_owned()))
            }
            Some(scheme) if scheme.eq_ignore_ascii_case("mssql") && url.contains("://") => {
                Ok(Self::Mssql(url.to_owned()))
            }
            Some(scheme)
                if (scheme.eq_ignore_ascii_case("clickhouse") || scheme.eq_ignore_ascii_case("clickhouses"))
                    && url.contains("://") =>
            {
                Ok(Self::Clickhouse(url.to_owned()))
            }
            Some("http" | "https" | "libsql") if url.contains("://") => libsql_target(url),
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

/// Whether a `sqlite:`, `turso:`, or `duckdb:` path carries a token parameter: it is a file name, so the
/// token would land on disk and in every message that prints the path.
fn names_token(path: &str) -> bool {
    path.to_ascii_lowercase().contains("authtoken=")
        || path
            .split(['?', '&', '#'])
            .any(|part| part.split_once('=').is_some_and(|(key, _)| is_token_key(key)))
}

fn file_url_with_token() -> CliError {
    CliError::config(
        "a `sqlite:`, `turso:`, or `duckdb:` URL names a file, not a server, so it takes no auth token; for a remote database use a `libsql://` or `http://` URL",
    )
}

/// Reads a libSQL URL: the token comes out of the query, and a URL with a user or a password is
/// refused, since the token has its own place and a password there would print.
fn libsql_target(url: &str) -> Result<Target, CliError> {
    let (scheme, rest) = url.split_once("://").unwrap_or_default();
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    if authority.contains('@') {
        return Err(CliError::config(format!(
            "a libSQL URL takes no user or password; pass the token as `?{TOKEN_PARAMETER}=` or in TURSO_AUTH_TOKEN"
        )));
    }
    if authority.is_empty() {
        return Err(CliError::config(format!("the {scheme}:// URL names no host")));
    }
    let (path, query) = tail.split_once('?').map_or((tail, ""), |(path, query)| (path, query));
    // A token written after a `#` is no parameter, so it would stay in the printable URL; the
    // fragment may follow the query.
    if tail.contains('#') {
        return Err(CliError::config(format!(
            "a libSQL URL takes no fragment; pass the token as `?{TOKEN_PARAMETER}=` or in TURSO_AUTH_TOKEN"
        )));
    }
    let mut token = None;
    let mut kept = Vec::new();
    for pair in query.split('&') {
        match pair.split_once('=') {
            Some((key, value)) if is_token_key(key) => {
                // The last one wins, and an empty value is no token.
                token = Some(percent_decode(value)).filter(|value| !value.is_empty()).map(Token);
            }
            _ if pair.is_empty() => {}
            _ => kept.push(pair),
        }
    }
    let mut url = format!("{scheme}://{authority}{path}");
    if !kept.is_empty() {
        url.push('?');
        url.push_str(&kept.join("&"));
    }
    Ok(Target::Libsql { url, token })
}

/// What the guard and the warnings read of a libSQL URL: its scheme and host.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LibsqlAddress {
    pub(crate) host: String,
    pub(crate) tls: bool,
}

impl LibsqlAddress {
    /// `url` is the text of a `Target::Libsql`, which has a host. `libsql://` and `https://` use TLS.
    pub(crate) fn parse(url: &str) -> Self {
        let (scheme, rest) = url.split_once("://").unwrap_or_default();
        let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
        Self {
            host: host_of(authority).map(percent_decode).unwrap_or_default(),
            tls: scheme != "http",
        }
    }

    /// Whether the host is `localhost`, a name under `.localhost` (RFC 6761: a server such as `sqld`
    /// reads its namespace from the first label of the host), or a loopback address. An unreadable
    /// host is not local.
    pub(crate) fn is_local(&self) -> bool {
        let host = self.host.strip_suffix('.').unwrap_or(&self.host);
        !host.is_empty()
            && (is_local_host(host)
                || host.len().checked_sub(".localhost".len()).is_some_and(|at| {
                    at > 0 && host.is_char_boundary(at) && host[at..].eq_ignore_ascii_case(".localhost")
                }))
    }

    /// Whether a token sent to this address crosses the network in clear text: it goes over `http://`
    /// to a host that is not local.
    pub(crate) fn sends_token_in_clear(&self, has_token: bool) -> bool {
        has_token && !self.tls && !self.is_local()
    }
}

/// The parts of a Postgres URL the guard and the `database:` commands read: where it connects and
/// which database it names. It never keeps the password.
///
/// It reads the URL the way `tokio-postgres` does, because that is the parser that connects: the
/// credentials end at the first `@` anywhere in the text, a `host` or `hostaddr` parameter adds a
/// host, and a parameter key may be percent-encoded. A reading that differs from that one could
/// call a remote server local, so anything the parser cannot read the same way is marked
/// unreadable and counts as remote.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PostgresAddress {
    /// Every host of the URL (the authority, then each `host` parameter), percent-decoded; a
    /// directory path is a Unix socket. Empty when the URL names none, which means the local
    /// socket.
    hosts: Vec<String>,
    /// Every `hostaddr` parameter: the address the driver connects to, whatever the host says.
    hostaddrs: Vec<String>,
    /// The `dbname` parameter, else the path, else the user, as libpq defaults the database to it.
    pub(crate) database: Option<String>,
    /// The URL has an `@` after its credentials, or a part the driver would reject; the hosts
    /// listed may not be where it connects, and may hold a piece of the password.
    unreadable: bool,
}

impl PostgresAddress {
    pub(crate) fn parse(url: &str) -> Self {
        let rest = url.trim().split_once("://").map_or("", |(_, rest)| rest);
        let (userinfo, rest) = rest.split_once('@').unwrap_or(("", rest));
        let mut unreadable = rest.contains('@');
        let (authority, tail) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
        let mut hosts = Vec::new();
        if !authority.is_empty() {
            for entry in authority.split(',') {
                match host_of(entry) {
                    Some(host) => hosts.push(percent_decode(host)),
                    None => unreadable = true,
                }
            }
        }
        let (path, query) = tail.split_once('?').map_or((tail, ""), |(path, query)| (path, query));
        let mut database = path
            .strip_prefix('/')
            .map(percent_decode)
            .filter(|name| !name.is_empty());
        let mut user = None;
        let mut hostaddrs = Vec::new();
        let pairs = query.split('&').collect::<Vec<_>>();
        for (at, pair) in pairs.iter().enumerate() {
            if pair.is_empty() && at + 1 == pairs.len() {
                continue;
            }
            let Some((key, value)) = pair.split_once('=') else {
                unreadable = true;
                continue;
            };
            let (key, value) = (percent_decode(key), percent_decode(value));
            if key.eq_ignore_ascii_case("host") {
                hosts.extend(value.split(',').map(str::to_owned));
            } else if key.eq_ignore_ascii_case("hostaddr") {
                hostaddrs.extend(value.split(',').map(str::to_owned));
            } else if key == "dbname" {
                database = Some(value).filter(|name| !name.is_empty());
            } else if key == "user" {
                user = Some(value).filter(|name| !name.is_empty());
            }
        }
        let user = user.or_else(|| {
            let user = userinfo.split_once(':').map_or(userinfo, |(user, _)| user);
            (!user.is_empty()).then(|| percent_decode(user))
        });
        Self {
            hosts,
            hostaddrs,
            database: database.or(user),
            unreadable,
        }
    }

    /// Whether the URL can only reach this machine: every host is `localhost`, a loopback
    /// address, or a socket directory, every `hostaddr` is a loopback address, and the URL is
    /// readable. A URL with no host counts, since the driver then uses the local socket.
    pub(crate) fn is_local(&self) -> bool {
        !self.unreadable
            && self.hosts.iter().all(|host| is_local_host(host))
            && self.hostaddrs.iter().all(|address| is_loopback(address))
    }

    /// The hosts as text for a prompt. An unreadable URL shows none, since what it holds may be
    /// part of the password.
    pub(crate) fn host_label(&self) -> String {
        if self.unreadable {
            return "an address Kiseri cannot read".to_owned();
        }
        let mut label = if self.hosts.is_empty() {
            "the local socket".to_owned()
        } else {
            self.hosts.join(", ")
        };
        if !self.hostaddrs.is_empty() {
            label.push_str(&format!(" (hostaddr {})", self.hostaddrs.join(", ")));
        }
        label
    }
}

/// The parts of a MySQL, SQL Server, or ClickHouse URL the guard and the `database:` commands read: where it
/// connects and which database it names. It never keeps the password.
///
/// It reads the URL the way the `url` crate does, because that is the parser `mysql_async` connects
/// with: the credentials end at the last `@` of the authority (a password may hold an `@`), the
/// database is the first path segment, and the host is kept as written, so a percent-encoded or
/// shortened spelling of `localhost` counts as remote. MySQL has no `host` or `hostaddr` parameter
/// to read, and a URL with no host is no URL for the driver. A SQL Server or ClickHouse URL has the same
/// shape.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MysqlAddress {
    host: Option<String>,
    /// The first path segment, percent-decoded.
    pub(crate) database: Option<String>,
}

impl MysqlAddress {
    pub(crate) fn parse(url: &str) -> Self {
        let rest = url.trim().split_once("://").map_or("", |(_, rest)| rest);
        let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let host_port = authority.rsplit_once('@').map_or(authority, |(_, host_port)| host_port);
        let host = host_of(host_port).filter(|host| !host.is_empty()).map(str::to_owned);
        let database = tail
            .strip_prefix('/')
            .map(|path| &path[..path.find(['/', '?', '#']).unwrap_or(path.len())])
            .map(percent_decode)
            .filter(|name| !name.is_empty());
        Self { host, database }
    }

    /// Whether the URL can only reach this machine: the host is `localhost` or a loopback address.
    /// A URL whose host cannot be read counts as remote.
    pub(crate) fn is_local(&self) -> bool {
        self.host
            .as_deref()
            .is_some_and(|host| host.eq_ignore_ascii_case("localhost") || is_loopback(host))
    }

    /// The host as text for a prompt.
    pub(crate) fn host_label(&self) -> String {
        self.host
            .clone()
            .unwrap_or_else(|| "an address Kiseri cannot read".to_owned())
    }
}

/// The same server with no database in the path, so a session can `create database` and
/// `drop database` without being inside the one it names. The credentials, host, port, and query
/// stay as written.
pub(crate) fn mysql_maintenance_url(url: &str) -> String {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let after_path = tail.find(['?', '#']).map_or("", |at| &tail[at..]);
    format!("{scheme}://{authority}{after_path}")
}

/// The URL of the `master` database on the same server, where `create database` and `drop database`
/// run: the path becomes `/master`, and the credentials, host, port, and query stay as written.
pub(crate) fn mssql_maintenance_url(url: &str) -> String {
    with_database(url, "master")
}

/// The URL of the `system` database on the same server, which every ClickHouse server has and
/// which nothing can drop: `create database` and `drop database` run there.
pub(crate) fn clickhouse_maintenance_url(url: &str) -> String {
    with_database(url, "system")
}

/// The host a `clickhouse://` URL sends its password to unencrypted, when that host is not local: the
/// driver sends the login with each request, and the scheme is plain HTTP.
#[cfg_attr(not(feature = "clickhouse"), allow(dead_code))]
pub(crate) fn clear_text_password_host(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let authority = &rest[..rest.find('/').unwrap_or(rest.len())];
    let (login, _) = authority.rsplit_once('@')?;
    let address = MysqlAddress::parse(url);
    (scheme.eq_ignore_ascii_case("clickhouse") && login.contains(':') && !address.is_local())
        .then(|| address.host_label())
}

/// `url` with its path replaced by `/<database>`; everything else stays as written.
fn with_database(url: &str, database: &str) -> String {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let after_path = tail.find(['?', '#']).map_or("", |at| &tail[at..]);
    format!("{scheme}://{authority}/{database}{after_path}")
}

fn is_loopback(address: &str) -> bool {
    address.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn is_local_host(host: &str) -> bool {
    host.starts_with('/') || host.eq_ignore_ascii_case("localhost") || is_loopback(host)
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
                .filter(|pair| percent_decode(pair.split('=').next().unwrap_or_default()) != "dbname")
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

/// The host of one `host[:port]` entry, without brackets or port; `None` when a bracket is not
/// closed or text follows it that is not a port.
fn host_of(entry: &str) -> Option<&str> {
    if let Some(inner) = entry.strip_prefix('[') {
        let (host, after) = inner.split_once(']')?;
        return (after.is_empty() || after.starts_with(':')).then_some(host);
    }
    Some(entry.split(':').next().unwrap_or_default())
}

/// Decodes `%XX` escapes; a malformed escape stays as written.
pub(crate) fn percent_decode(text: &str) -> String {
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
/// The userinfo ends at the last `@`, so a password that holds `/`, `?`, `#`, or `@` is hidden
/// whole; a query value after an `@` hides with it. Text that is not a URL with `://` comes back
/// as `<hidden>`, since it may be a key-value connection string.
pub(crate) fn mask_url(url: &str) -> String {
    // The token goes first: it may hold an `@`, which would end the userinfo early.
    let url = &mask_token(url);
    let Some((scheme, rest)) = url.split_once("://") else {
        return if url.starts_with("sqlite:") || url.starts_with("turso:") || url.starts_with("duckdb:") {
            url.to_owned()
        } else {
            "<hidden>".to_owned()
        };
    };
    // A user never holds `/`, `?`, or `#`; a colon after one is part of a path or a query, and the
    // text before the `@` is no userinfo.
    if let Some((userinfo, after)) = rest.rsplit_once('@')
        && let Some((user, _)) = userinfo.split_once(':')
        && !user.contains(['/', '?', '#'])
    {
        return format!("{scheme}://{user}:***@{}", mask_query(after));
    }
    format!("{scheme}://{}", mask_query(rest))
}

/// Replaces the value of every token parameter (`authToken`, `auth_token`, `jwt`) after the first
/// `?` or `#` with `***`. A `#` also ends a pair: a token written in a fragment stays hidden.
fn mask_token(url: &str) -> String {
    let Some(at) = url.find(['?', '#']) else {
        return url.to_owned();
    };
    let (head, rest) = url.split_at(at + 1);
    let masked = rest
        .split_inclusive(['&', '#'])
        .map(|piece| {
            let (pair, delimiter) = match piece.strip_suffix(['&', '#']) {
                Some(pair) => (pair, &piece[pair.len()..]),
                None => (piece, ""),
            };
            match pair.split_once('=') {
                Some((key, _)) if is_token_key(key) => format!("{key}=***{delimiter}"),
                _ => piece.to_owned(),
            }
        })
        .collect::<String>();
    format!("{head}{masked}")
}

/// Hides every `password` value after the first `?` or `#`. A `#` ends a pair, matching
/// [`mask_token`]: a password written after a fragment stays hidden.
fn mask_query(tail: &str) -> String {
    let Some(at) = tail.find(['?', '#']) else {
        return tail.to_owned();
    };
    let (path, rest) = tail.split_at(at);
    let delimiter = &rest[..1];
    let query = rest[1..]
        .split_inclusive(['&', '#'])
        .map(|piece| {
            let (pair, delimiter) = match piece.strip_suffix(['&', '#']) {
                Some(pair) => (pair, &piece[pair.len()..]),
                None => (piece, ""),
            };
            match pair.split_once('=') {
                Some((key, _)) if percent_decode(key).eq_ignore_ascii_case("password") => {
                    format!("{key}=***{delimiter}")
                }
                _ => piece.to_owned(),
            }
        })
        .collect::<String>();
    format!("{path}{delimiter}{query}")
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
    fn the_mysql_scheme_opens_mysql() {
        for url in [
            "mysql://harry@localhost/hogwarts",
            "MYSQL://harry:wand@db.example.com:3307/hogwarts?x=1",
        ] {
            assert_eq!(Target::parse(url, &base()).unwrap(), Target::Mysql(url.to_owned()));
        }
    }

    #[test]
    fn the_mariadb_scheme_opens_the_mysql_driver() {
        for url in [
            "mariadb://snape:potions@db.example.com/hogwarts",
            "MariaDB://snape:potions@h/db",
        ] {
            assert_eq!(Target::parse(url, &base()).unwrap(), Target::Mysql(url.to_owned()));
        }
    }

    #[test]
    fn a_mariadb_url_masks_its_password_and_names_its_database() {
        assert_eq!(
            mask_url("mariadb://snape:potions@db.example.com:3307/hogwarts?x=1"),
            "mariadb://snape:***@db.example.com:3307/hogwarts?x=1"
        );
        let address = MysqlAddress::parse("mariadb://snape:pa@ss@127.0.0.1:3307/hogwarts");
        assert_eq!(address.database.as_deref(), Some("hogwarts"));
        assert!(address.is_local());
        assert_eq!(
            mysql_maintenance_url("mariadb://snape:potions@localhost/hogwarts?x=1"),
            "mariadb://snape:potions@localhost?x=1"
        );
    }

    #[test]
    fn a_mysql_address_reads_the_host_and_the_database_as_the_driver_does() {
        let read = |url: &str| {
            let address = MysqlAddress::parse(url);
            (address.host_label(), address.database.clone(), address.is_local())
        };
        assert_eq!(
            read("mysql://harry@localhost/hogwarts"),
            ("localhost".into(), Some("hogwarts".into()), true)
        );
        assert_eq!(
            read("mysql://harry:pa@ss@127.0.0.1:3307/hogwarts?x=1"),
            ("127.0.0.1".into(), Some("hogwarts".into()), true)
        );
        assert_eq!(read("mysql://[::1]/hogwarts"), ("::1".into(), Some("hogwarts".into()), true));
        assert_eq!(
            read("mysql://db.example.com/hogwarts%20hall"),
            ("db.example.com".into(), Some("hogwarts hall".into()), false)
        );
        assert_eq!(read("mysql://localhost"), ("localhost".into(), None, true));
        assert_eq!(read("mysql://localhost/"), ("localhost".into(), None, true));
        // A host written another way is remote, and so is a URL whose host cannot be read.
        assert!(!read("mysql://%6Cocalhost/hogwarts").2);
        assert!(!read("mysql://127.1/hogwarts").2);
        assert!(!read("mysql:///hogwarts").2);
        // An `@` in the query is not the end of the credentials, so it cannot turn a remote host local.
        assert_eq!(
            read("mysql://harry@db.example.com/hogwarts?x=a@localhost"),
            ("db.example.com".into(), Some("hogwarts".into()), false)
        );
    }

    #[test]
    fn the_maintenance_url_drops_only_the_database() {
        assert_eq!(
            mysql_maintenance_url("mysql://harry:pa%2Fss@db.example.com:3307/hogwarts?require_ssl=true#x"),
            "mysql://harry:pa%2Fss@db.example.com:3307?require_ssl=true#x"
        );
        assert_eq!(
            mysql_maintenance_url("mysql://harry@localhost/hogwarts"),
            "mysql://harry@localhost"
        );
        assert_eq!(mysql_maintenance_url("mysql://harry@localhost"), "mysql://harry@localhost");
    }

    #[test]
    fn the_mssql_scheme_opens_sql_server() {
        for url in [
            "mssql://harry:wand@localhost/hogwarts",
            "MSSQL://harry:wand@db.example.com:1444/hogwarts?trust_server_certificate=true",
        ] {
            assert_eq!(Target::parse(url, &base()).unwrap(), Target::Mssql(url.to_owned()));
        }
        assert!(message("sqlserver://harry:SECRETPW@localhost/hogwarts").contains("mssql://"));
        assert!(!message("sqlserver://harry:SECRETPW@localhost/hogwarts").contains("SECRETPW"));
    }

    #[test]
    fn the_clickhouse_schemes_open_clickhouse_and_hide_the_password() {
        for url in [
            "clickhouse://harry:wand@localhost/hogwarts",
            "clickhouses://harry:wand@db.example.com:9443/hogwarts",
            "ClickHouse://harry:wand@localhost/hogwarts",
        ] {
            assert_eq!(Target::parse(url, &base()).unwrap(), Target::Clickhouse(url.to_owned()));
        }
        assert_eq!(
            mask_url("clickhouses://harry:w/a@nd@localhost:8443/hogwarts"),
            "clickhouses://harry:***@localhost:8443/hogwarts"
        );
        assert_eq!(
            mask_url("clickhouse://harry@localhost/hogwarts?password=SECRETPW"),
            "clickhouse://harry@localhost/hogwarts?password=***"
        );
        assert_eq!(
            clickhouse_maintenance_url("clickhouse://harry:pa%2Fss@db.example.com:8123/hogwarts"),
            "clickhouse://harry:pa%2Fss@db.example.com:8123/system"
        );
        assert_eq!(
            clickhouse_maintenance_url("clickhouse://harry@localhost"),
            "clickhouse://harry@localhost/system"
        );
    }

    #[test]
    fn a_password_in_clear_text_to_a_remote_clickhouse_is_noticed() {
        let host = |url| clear_text_password_host(url);
        assert_eq!(
            host("ClickHouse://harry:wand@db.example.com:8123/hogwarts").as_deref(),
            Some("db.example.com")
        );
        assert_eq!(host("clickhouses://harry:wand@db.example.com/hogwarts"), None);
        assert_eq!(host("clickhouse://harry:wand@localhost/hogwarts"), None);
        assert_eq!(host("clickhouse://harry@db.example.com/hogwarts"), None);
    }

    #[test]
    fn the_mssql_maintenance_url_points_at_master() {
        assert_eq!(
            mssql_maintenance_url("mssql://harry:pa%2Fss@db.example.com:1444/hogwarts?encrypt=true"),
            "mssql://harry:pa%2Fss@db.example.com:1444/master?encrypt=true"
        );
        assert_eq!(
            mssql_maintenance_url("mssql://harry@localhost/hogwarts"),
            "mssql://harry@localhost/master"
        );
        assert_eq!(
            mssql_maintenance_url("mssql://harry@localhost"),
            "mssql://harry@localhost/master"
        );
    }

    #[test]
    fn masking_hides_the_sql_server_password_in_a_url_and_an_ado_string() {
        assert_eq!(
            mask_url("mssql://harry:wand@localhost:1433/hogwarts?encrypt=true"),
            "mssql://harry:***@localhost:1433/hogwarts?encrypt=true"
        );
        assert_eq!(
            mask_url("mssql://harry:p@ss:word@localhost/hogwarts"),
            "mssql://harry:***@localhost/hogwarts"
        );
        assert_eq!(
            mask_url("mssql://localhost/hogwarts?Password=SECRETPW&encrypt=true"),
            "mssql://localhost/hogwarts?Password=***&encrypt=true"
        );
        // An ADO string has no `://`, so nothing of it prints.
        assert_eq!(
            mask_url("Server=tcp:localhost,1433;User Id=harry;Password=SECRETPW;Database=hogwarts"),
            "<hidden>"
        );
        assert!(
            message("Server=tcp:localhost,1433;Password=SECRETPW")
                .find("SECRETPW")
                .is_none()
        );
    }

    #[test]
    fn an_empty_sqlite_path_is_an_error() {
        assert!(message("sqlite:").contains("names no file"));
        assert!(message("sqlite://").contains("names no file"));
    }

    #[test]
    fn an_unsupported_scheme_lists_the_supported_ones_and_masks_the_password() {
        let shown = message("ftp://db.example.com/hogwarts?authToken=Horcrux");
        assert!(shown.contains("authToken=***") && !shown.contains("Horcrux"), "{shown}");
        let shown = message("redis://snape:potions@db.example.com/hogwarts");
        assert!(shown.contains("redis://snape:***@db.example.com/hogwarts"), "{shown}");
        assert!(!shown.contains("potions"));
        assert!(shown.contains("mysql://") && shown.contains("postgres://") && shown.contains("sqlite:"));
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
        assert_eq!(
            mask_url("mysql://harry:wand@localhost:3306/hogwarts?require_ssl=true"),
            "mysql://harry:***@localhost:3306/hogwarts?require_ssl=true"
        );
        assert_eq!(mask_url("sqlite:wizards.db"), "sqlite:wizards.db");
        assert_eq!(mask_url("host=db password=wand"), "<hidden>");
    }

    #[test]
    fn masking_hides_a_password_that_holds_url_delimiters() {
        for (url, masked) in [
            ("mysql://harry:pa/SECRETPW@h/db", "mysql://harry:***@h/db"),
            ("mysql://harry:pa?SECRETPW@h/db", "mysql://harry:***@h/db"),
            ("mysql://harry:pa#SECRETPW@h/db", "mysql://harry:***@h/db"),
            ("mysql://harry:pa@SECRETPW@h/db?x=1", "mysql://harry:***@h/db?x=1"),
            ("postgres://:pa/SECRETPW@h/db", "postgres://:***@h/db"),
            // The last `@` is in the query, so the userinfo covers everything before it.
            ("postgres://harry:SECRETPW@h/db?application_name=x@y", "postgres://harry:***@y"),
            (
                "postgres://h/db?password=SECRETPW&application_name=x@y",
                "postgres://h/db?password=***&application_name=x@y",
            ),
            (
                "postgres://h/db?x=1#&%70assword=SECRETPW",
                "postgres://h/db?x=1#&%70assword=***",
            ),
            ("postgres://h/db?password=SECRETPW:x@y", "postgres://h/db?password=***"),
            ("postgres://h/db?x=1#password=SECRETPW", "postgres://h/db?x=1#password=***"),
            ("postgres://h/db#password=SECRETPW", "postgres://h/db#password=***"),
        ] {
            let shown = mask_url(url);
            assert_eq!(shown, masked);
            assert!(!shown.contains("SECRETPW") && !shown.contains("pa/"), "{shown}");
        }
    }

    #[test]
    fn duckdb_forms_resolve_against_the_base() {
        assert_eq!(Target::parse("duckdb::memory:", &base()).unwrap(), Target::DuckdbMemory);
        assert_eq!(Target::parse("duckdb://:memory:", &base()).unwrap(), Target::DuckdbMemory);
        assert_eq!(
            Target::parse("duckdb:wizards.db", &base()).unwrap(),
            Target::DuckdbFile("/srv/hogwarts/wizards.db".into())
        );
        assert_eq!(
            Target::parse("duckdb://data/wizards.duckdb", &base()).unwrap(),
            Target::DuckdbFile("/srv/hogwarts/data/wizards.duckdb".into())
        );
        assert_eq!(
            Target::parse("duckdb:///var/db/wizards.db", &base()).unwrap(),
            Target::DuckdbFile("/var/db/wizards.db".into())
        );
        assert_eq!(
            Target::parse("duckdb:/var/db/wizards.db", &base()).unwrap(),
            Target::DuckdbFile("/var/db/wizards.db".into())
        );
        assert!(message("duckdb:").contains("names no file"));
        assert!(message("duckdb://").contains("names no file"));
    }

    #[test]
    fn turso_forms_resolve_against_the_base() {
        assert_eq!(Target::parse("turso::memory:", &base()).unwrap(), Target::TursoMemory);
        assert_eq!(Target::parse("turso://:memory:", &base()).unwrap(), Target::TursoMemory);
        assert_eq!(
            Target::parse("turso:wizards.db", &base()).unwrap(),
            Target::TursoFile("/srv/hogwarts/wizards.db".into())
        );
        assert_eq!(
            Target::parse("turso://data/wizards.db", &base()).unwrap(),
            Target::TursoFile("/srv/hogwarts/data/wizards.db".into())
        );
        assert_eq!(
            Target::parse("turso:///var/db/wizards.db", &base()).unwrap(),
            Target::TursoFile("/var/db/wizards.db".into())
        );
        assert!(message("turso:").contains("names no file"));
    }

    fn libsql(url: &str) -> (String, Option<String>) {
        match Target::parse(url, &base()).unwrap() {
            Target::Libsql { url, token } => (url, token.map(|token| token.expose().to_owned())),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn libsql_urls_dispatch_and_the_token_comes_out_of_the_query() {
        assert_eq!(libsql("http://127.0.0.1:8080"), ("http://127.0.0.1:8080".to_owned(), None));
        assert_eq!(
            libsql("libsql://hogwarts-harry.turso.io?authToken=Horcrux"),
            ("libsql://hogwarts-harry.turso.io".to_owned(), Some("Horcrux".to_owned()))
        );
        assert_eq!(
            libsql("https://hogwarts.example.com/v2?x=1&authtoken=Horcrux&y=2"),
            ("https://hogwarts.example.com/v2?x=1&y=2".to_owned(), Some("Horcrux".to_owned()))
        );
        assert_eq!(
            libsql("http://localhost:8080/?%61uthToken=a%40b"),
            ("http://localhost:8080/".to_owned(), Some("a@b".to_owned()))
        );
        // An empty value is no token, so TURSO_AUTH_TOKEN can supply one.
        assert_eq!(
            libsql("http://localhost:8080?authToken="),
            ("http://localhost:8080".to_owned(), None)
        );
    }

    #[test]
    fn a_libsql_url_with_a_password_or_no_host_is_refused_without_echoing_it() {
        let shown = message("libsql://harry:Horcrux@hogwarts.turso.io");
        assert!(
            shown.contains("takes no user or password") && !shown.contains("Horcrux"),
            "{shown}"
        );
        assert!(message("https://").contains("names no host"));
        let shown = message("libsql://hogwarts.turso.io/#authToken=Horcrux");
        assert!(shown.contains("takes no fragment") && !shown.contains("Horcrux"), "{shown}");
    }

    #[test]
    fn a_fragment_after_the_query_is_refused_and_every_token_key_comes_out() {
        for url in [
            "http://hogwarts.example.com/?x=1#authToken=Horcrux",
            "http://hogwarts.example.com?x=1#jwt=Horcrux",
            "http://hogwarts.example.com#auth_token=Horcrux",
        ] {
            let shown = message(url);
            assert!(shown.contains("takes no fragment") && !shown.contains("Horcrux"), "{shown}");
        }
        for key in ["authToken", "auth_token", "JWT", "%6Awt"] {
            assert_eq!(
                libsql(&format!("https://hogwarts.example.com/v2?x=1&{key}=Horcrux")),
                ("https://hogwarts.example.com/v2?x=1".to_owned(), Some("Horcrux".to_owned())),
                "{key}"
            );
        }
    }

    #[test]
    fn a_file_url_with_a_token_is_refused_without_echoing_it() {
        for url in [
            "turso://hogwarts.example.com?authToken=Horcrux",
            "turso:wizards.db?AUTHTOKEN=Horcrux",
            "sqlite://hogwarts.example.com/db?x=1&authToken=Horcrux",
            "sqlite:wizards.db?jwt=Horcrux",
            "sqlite:wizards.db#auth_token=Horcrux",
            "duckdb:wizards.db?authToken=Horcrux",
            "duckdb://hogwarts.example.com/db?x=1&jwt=Horcrux",
        ] {
            let shown = message(url);
            assert!(
                shown.contains("takes no auth token") && shown.contains("libsql://") && !shown.contains("Horcrux"),
                "{shown}"
            );
        }
        // A file name that only looks close is a file.
        assert_eq!(
            Target::parse("sqlite:jwt.db", &base()).unwrap(),
            Target::SqliteFile("/srv/hogwarts/jwt.db".into())
        );
    }

    #[test]
    fn a_target_never_prints_its_token() {
        let target = Target::parse("http://localhost:8080?authToken=Horcrux", &base()).unwrap();
        assert!(!format!("{target:?}").contains("Horcrux"));
    }

    #[test]
    fn a_libsql_address_names_its_host_and_whether_it_uses_tls() {
        let address = LibsqlAddress::parse("libsql://hogwarts-harry.turso.io");
        assert_eq!(
            (address.host.as_str(), address.tls, address.is_local()),
            ("hogwarts-harry.turso.io", true, false)
        );
        let address = LibsqlAddress::parse("http://[::1]:8080/");
        assert_eq!((address.host.as_str(), address.tls, address.is_local()), ("::1", false, true));
        assert!(LibsqlAddress::parse("http://LOCALHOST:8080").is_local());
        assert!(!LibsqlAddress::parse("http://127.0.0.1.example.com").is_local());
    }

    #[test]
    fn a_name_under_dot_localhost_is_local() {
        for url in [
            "http://hogwarts.localhost:8080",
            "http://a.b.LOCALHOST/",
            "http://hogwarts.localhost.:8080",
            "libsql://hogwarts.localhost",
        ] {
            assert!(LibsqlAddress::parse(url).is_local(), "{url}");
        }
        for url in [
            "http://notlocalhost:8080",
            "http://hogwarts-localhost:8080",
            "http://localhost.example.com:8080",
            "http://hogwarts.localhost.example.com",
            "http://.localhost.evil.test",
            "http://.localhost",
        ] {
            assert!(!LibsqlAddress::parse(url).is_local(), "{url}");
        }
    }

    #[test]
    fn only_a_token_over_http_to_a_remote_host_travels_in_clear_text() {
        let clear = |url: &str, token| LibsqlAddress::parse(url).sends_token_in_clear(token);
        assert!(clear("http://sqld.hogwarts.example.com:8080", true));
        assert!(!clear("http://sqld.hogwarts.example.com:8080", false));
        assert!(!clear("http://127.0.0.1:8080", true));
        assert!(!clear("http://hogwarts.localhost:8080", true));
        assert!(!clear("https://sqld.hogwarts.example.com", true));
    }

    #[test]
    fn masking_hides_the_auth_token_wherever_it_sits() {
        for (url, masked) in [
            ("libsql://h.turso.io?authToken=SECRETPW", "libsql://h.turso.io?authToken=***"),
            ("libsql://h.turso.io?x=1&jwt=SECRETPW", "libsql://h.turso.io?x=1&jwt=***"),
            (
                "libsql://h.turso.io?auth_token=SECRETPW&x=1",
                "libsql://h.turso.io?auth_token=***&x=1",
            ),
            ("http://h/?x=1#authToken=SECRETPW", "http://h/?x=1#authToken=***"),
            ("http://h/#jwt=SECRETPW", "http://h/#jwt=***"),
            (
                "https://h.example.com/v2?x=1&authtoken=SECRETPW&y=2",
                "https://h.example.com/v2?x=1&authtoken=***&y=2",
            ),
            // An `@` in the token would otherwise end the userinfo early and show the rest.
            (
                "http://localhost:8080/?authToken=SECRETPW@tail",
                "http://localhost:8080/?authToken=***",
            ),
            (
                "http://localhost:8080/?%61uthToken=SECRETPW",
                "http://localhost:8080/?%61uthToken=***",
            ),
        ] {
            let shown = mask_url(url);
            assert_eq!(shown, masked);
            assert!(!shown.contains("SECRETPW") && !shown.contains("tail"), "{shown}");
        }
        assert_eq!(mask_url("turso:wizards.db"), "turso:wizards.db");
        assert_eq!(mask_url("duckdb:wizards.db"), "duckdb:wizards.db");
        assert_eq!(mask_url("duckdb::memory:"), "duckdb::memory:");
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
        assert_eq!(moved.hosts, ["localhost", "db.example.com"]);
        assert!(!moved.is_local());
        assert!(!PostgresAddress::parse("postgres://localhost,db.example.com/x").is_local());
        assert!(PostgresAddress::parse("postgres://LOCALHOST/x").is_local());
        assert!(PostgresAddress::parse("postgres://127.0.0.2/x").is_local());
        assert!(!PostgresAddress::parse("postgres://127.0.0.2/x?hostaddr=192.0.2.1").is_local());
    }

    #[test]
    fn a_url_that_can_reach_another_machine_is_not_local() {
        for url in [
            "postgres://localhost/h?hostaddr=192.0.2.1",
            "postgres:///h?hostaddr=192.0.2.1",
            "postgres://localhost/h?application_name=x@prod.example.invalid",
            "postgres://harry@localhost/h?application_name=x@prod.example.invalid",
            "postgres://prod.example.invalid/h?host=localhost",
            "postgres://127.0.0.1:1/h?%68ost=prod.example.invalid",
            "postgres://localhost/h?HOST=prod.example.invalid",
            "postgres://localhost/h?host=localhost,prod.example.invalid",
            "postgres://harry:pa@ss@localhost/h",
            "postgres://localhost#@prod.example.invalid/h",
            "postgres://localhost/h?hostaddr=",
            "postgres://[::1/h",
            "postgres://[::1]x/h",
            "postgres://localhost/h?sslmode",
            "postgres://localhost,/h",
            "postgres://[::ffff:127.0.0.1]/h",
        ] {
            assert!(!PostgresAddress::parse(url).is_local(), "{url}");
        }
    }

    #[test]
    fn a_url_that_only_reaches_this_machine_is_local() {
        for url in [
            "postgres://localhost/h",
            "postgres://harry:wand@127.0.0.1:5433/h?sslmode=disable",
            "postgres://127.9.9.9/h",
            "postgres://[::1]/h",
            "postgres:///h",
            "postgres://harry@/h",
            "postgres://localhost/h?hostaddr=127.0.0.1&host=localhost",
            "postgres://localhost/h?application_name=hogwarts&",
            "postgres:///h?host=/var/run/postgresql",
        ] {
            assert!(PostgresAddress::parse(url).is_local(), "{url}");
        }
    }

    #[test]
    fn an_unreadable_url_shows_no_host() {
        let address = PostgresAddress::parse("postgres://harry:SECRETPW@localhost/h");
        assert!(!address.host_label().contains("SECRETPW"));
        let address = PostgresAddress::parse("postgres://harry:pa@SECRETPW@localhost/h");
        assert!(!address.host_label().contains("SECRETPW"));
        let address = PostgresAddress::parse("postgres://localhost/h?hostaddr=192.0.2.1");
        assert!(address.host_label().contains("192.0.2.1"));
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
            maintenance_url("postgres://localhost/hogwarts?%64bname=azkaban&sslmode=disable"),
            "postgres://localhost/postgres?sslmode=disable"
        );
        assert_eq!(
            maintenance_url("postgres://harry@/hogwarts?host=/var/run/postgresql"),
            "postgres://harry@/postgres?host=/var/run/postgresql"
        );
    }
}
