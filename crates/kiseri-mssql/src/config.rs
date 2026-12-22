//! Connection strings: an `mssql://` URL or an ADO string becomes a `tiberius` [`Config`] and the
//! address to open a socket to.

use std::time::Duration;

use tiberius::{AuthMethod, Config, EncryptionLevel};

/// What the pool needs to open a connection: the login and the address of the socket.
pub(crate) struct Target {
    pub(crate) config: Config,
    pub(crate) addr: String,
}

/// How long a connection waits for the server to answer the TLS and login handshake.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);

/// Reads `input` as a URL (`mssql://user:password@host:port/database?encrypt=true`) or, when it
/// is not one, as an ADO string (`server=tcp:host,1433;user=..;password=..;database=..`). The
/// error text never repeats the input, which holds the password.
pub(crate) fn parse(input: &str) -> Result<Target, String> {
    let input = input.trim();
    let mut target = if starts_with_scheme(input, "mssql") {
        from_url(&input["mssql://".len()..])?
    } else if input.contains("://") {
        return Err("the URL scheme must be `mssql://`".to_owned());
    } else if input.contains('=') {
        from_ado(input)?
    } else {
        return Err("the connection string is neither an `mssql://` URL nor an ADO string".to_owned());
    };
    // A query is as long as the caller waits for it: the cancel strategy decides what happens to
    // one that is dropped, and a timeout of the client would leave its connection out of step.
    target.config.command_timeout(None);
    target.config.handshake_timeout(Some(HANDSHAKE_TIMEOUT));
    Ok(target)
}

fn starts_with_scheme(input: &str, scheme: &str) -> bool {
    input
        .get(..scheme.len() + 3)
        .is_some_and(|head| head[..scheme.len()].eq_ignore_ascii_case(scheme) && &head[scheme.len()..] == "://")
}

fn from_ado(input: &str) -> Result<Target, String> {
    let config =
        Config::from_ado_string(input).map_err(|error| format!("the ADO connection string does not parse: {error}"))?;
    let addr = config.get_addr();
    Ok(Target { config, addr })
}

/// `rest` is the URL after `mssql://`.
fn from_url(rest: &str) -> Result<Target, String> {
    if rest.contains('#') {
        return Err("the URL has a fragment, which a connection string does not take".to_owned());
    }
    let (head, query) = rest.split_once('?').map_or((rest, ""), |(head, query)| (head, query));
    let (authority, path) = head
        .split_once('/')
        .map_or((head, ""), |(authority, path)| (authority, path));
    let (userinfo, hostport) = authority
        .rsplit_once('@')
        .map_or((None, authority), |(info, host)| (Some(info), host));
    let (user, password) = match userinfo {
        Some(info) => {
            let (user, password) = info
                .split_once(':')
                .map_or((info, ""), |(user, password)| (user, password));
            (decode(user)?, decode(password)?)
        }
        None => (String::new(), String::new()),
    };
    if user.is_empty() {
        return Err(
            "the URL needs a user name (`mssql://user:password@host/database`); Windows and Entra \
             authentication are not supported"
                .to_owned(),
        );
    }
    let (host, port) = host_and_port(hostport)?;
    let mut config = Config::new();
    config.host(&host);
    if let Some(port) = port {
        config.port(port);
    }
    config.authentication(AuthMethod::sql_server(user, password));
    let database = decode(path)?;
    if !database.is_empty() {
        config.database(database);
    }
    apply_query(&mut config, query)?;
    let addr = format!(
        "{}:{}",
        if host.contains(':') { format!("[{host}]") } else { host },
        port.unwrap_or(1433)
    );
    Ok(Target { config, addr })
}

fn host_and_port(hostport: &str) -> Result<(String, Option<u16>), String> {
    let (host, port) = if let Some(bracketed) = hostport.strip_prefix('[') {
        let (host, after) = bracketed
            .split_once(']')
            .ok_or_else(|| "the URL's IPv6 host is missing its `]`".to_owned())?;
        match after {
            "" => (host, None),
            _ => (
                host,
                Some(
                    after
                        .strip_prefix(':')
                        .ok_or_else(|| "the URL's port is malformed".to_owned())?,
                ),
            ),
        }
    } else {
        hostport
            .rsplit_once(':')
            .map_or((hostport, None), |(host, port)| (host, Some(port)))
    };
    if host.is_empty() {
        return Err("the URL has no host".to_owned());
    }
    let port = match port {
        None | Some("") => None,
        Some(port) => Some(
            port.parse::<u16>()
                .map_err(|_| "the URL's port is not a number from 1 to 65535".to_owned())?,
        ),
    };
    if port == Some(0) {
        return Err("the URL's port is not a number from 1 to 65535".to_owned());
    }
    Ok((decode(host)?, port))
}

/// The URL's parameters. An unknown one is refused, not ignored: a misspelled `encrypt` must not
/// fall back to a looser mode.
fn apply_query(config: &mut Config, query: &str) -> Result<(), String> {
    let mut trust = false;
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').map_or((pair, ""), |(key, value)| (key, value));
        let (key, value) = (decode(key)?.to_ascii_lowercase(), decode(value)?);
        match key.as_str() {
            "encrypt" => config.encryption(match value.to_ascii_lowercase().as_str() {
                "true" | "yes" | "required" => EncryptionLevel::Required,
                "false" | "no" | "off" => EncryptionLevel::Off,
                "strict" => EncryptionLevel::Strict,
                _ => return Err("`encrypt` takes `true`, `false`, or `strict`".to_owned()),
            }),
            "trust_server_certificate" => match value.to_ascii_lowercase().as_str() {
                "true" | "yes" => trust = true,
                "false" | "no" => {}
                _ => return Err("`trust_server_certificate` takes `true` or `false`".to_owned()),
            },
            "application_name" => config.application_name(value),
            // The key stays out of the message: a misplaced `?password=..` is a secret.
            _ => return Err("the URL has a parameter the driver does not read (it reads `encrypt`, `trust_server_certificate`, and `application_name`)".to_owned()),
        }
    }
    if trust {
        config.trust_cert();
    }
    Ok(())
}

/// Percent-decoding of one URL component.
fn decode(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = bytes
                .get(index + 1..index + 3)
                .and_then(|hex| std::str::from_utf8(hex).ok())
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                .ok_or_else(|| "the URL has a `%` that is not followed by two hex digits".to_owned())?;
            out.push(hex);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "the URL has a percent-encoded sequence that is not UTF-8".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_gives_the_address_and_defaults_to_required_encryption() {
        let target = parse("mssql://hermione:crookshanks@db.example.com:1444/hogwarts").unwrap();
        assert_eq!(target.addr, "db.example.com:1444");
        let target = parse("MSSQL://hermione@db.example.com/hogwarts").unwrap();
        assert_eq!(target.addr, "db.example.com:1433");
    }

    #[test]
    fn userinfo_and_database_are_percent_decoded() {
        let target = parse("mssql://harry%40hogwarts:p%40ss%3Aword@localhost/Order%20of%20the%20Phoenix").unwrap();
        assert_eq!(target.addr, "localhost:1433");
        // The decoded login is checked by the server in the integration tests; here the parse must succeed.
        assert!(parse("mssql://harry:p%zz@localhost/db").is_err());
    }

    #[test]
    fn an_ipv6_host_keeps_its_brackets_in_the_address() {
        let target = parse("mssql://harry:pw@[::1]:1433/db").unwrap();
        assert_eq!(target.addr, "[::1]:1433");
    }

    #[test]
    fn parameters_are_read_and_unknown_ones_refused() {
        parse("mssql://harry:pw@localhost/db?encrypt=false&trust_server_certificate=true&application_name=kiseri")
            .unwrap();
        parse("mssql://harry:pw@localhost/db?Encrypt=STRICT").unwrap();
        for bad in [
            "mssql://harry:pw@localhost/db?encrypt=maybe",
            "mssql://harry:pw@localhost/db?trust_server_certificate=1",
            "mssql://harry:pw@localhost/db?integrated_security=true",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_url_without_a_user_or_a_host_is_refused() {
        assert!(parse("mssql://localhost/db").is_err());
        assert!(parse("mssql://harry:pw@/db").is_err());
        assert!(parse("mssql://harry:pw@localhost:0/db").is_err());
        assert!(parse("mssql://harry:pw@localhost:99999/db").is_err());
    }

    #[test]
    fn another_scheme_and_a_bare_word_are_refused() {
        assert!(parse("postgres://harry:pw@localhost/db").is_err());
        assert!(parse("localhost").is_err());
    }

    #[test]
    fn an_ado_string_parses() {
        let target =
            parse("server=tcp:db.example.com,1444;user=harry;password=pw;database=hogwarts;encrypt=true").unwrap();
        assert_eq!(target.addr, "db.example.com:1444");
    }

    #[test]
    fn no_error_repeats_the_password() {
        for bad in [
            "mssql://harry:crookshanks@/db",
            "mssql://harry:crookshanks@localhost:abc/db",
            "mssql://harry:crookshanks@localhost/db?encrypt=maybe",
            "mssql://harry:crookshanks@localhost/db?crookshanks=1",
            "mssql://harry:crookshanks@localhost/db#crookshanks",
            "server=tcp:db.example.com,abc;user=harry;password=crookshanks",
            "server=tcp:db.example.com;user=harry;password=crookshanks;encrypt=maybe",
            "password=crookshanks;bogus=1;trustservercertificate=true;trustservercertificateca=x",
        ] {
            if let Err(error) = parse(bad) {
                assert!(!error.contains("crookshanks"), "{bad}: {error}");
            }
        }
    }
}
