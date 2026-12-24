//! Connection strings: a `clickhouse://` or `clickhouses://` URL becomes the HTTP address, the
//! login, and the database.

/// What a connection string names.
pub(crate) struct Target {
    /// The address requests go to, `http://host:port/` or `https://host:port/`.
    pub(crate) address: String,
    pub(crate) user: Option<String>,
    pub(crate) password: Option<String>,
    pub(crate) database: Option<String>,
}

/// Reads `clickhouse://user:password@host:port/database` (plain HTTP, port 8123) or the same with
/// `clickhouses://` (TLS, port 8443). The error text never repeats the input, which holds the
/// password.
pub(crate) fn parse(input: &str) -> Result<Target, String> {
    let (scheme, rest) = input
        .trim()
        .split_once("://")
        .ok_or("the connection string is not a `clickhouse://` or `clickhouses://` URL")?;
    let (http, default_port) = match scheme.to_ascii_lowercase().as_str() {
        "clickhouse" => ("http", 8123),
        "clickhouses" => ("https", 8443),
        _ => return Err("the URL scheme must be `clickhouse://` or `clickhouses://`".to_owned()),
    };
    if rest.contains('#') {
        return Err("the URL has a fragment, which a connection string does not take".to_owned());
    }
    if rest.contains('?') {
        // The text stays out of the message: a misplaced `?password=..` is a secret.
        return Err(
            "the URL has parameters, which the driver does not read; set them with the builder's `setting`".to_owned(),
        );
    }
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (login, host_port) = authority
        .rsplit_once('@')
        .map_or((None, authority), |(login, host)| (Some(login), host));
    let (user, password) = match login {
        Some(login) => match login.split_once(':') {
            Some((user, password)) => (decode(user)?, Some(decode(password)?)),
            None => (decode(login)?, None),
        },
        None => (String::new(), None),
    };
    if user.is_empty() && password.is_some() {
        return Err("the URL has a password and no user name".to_owned());
    }
    let (host, port) = host_and_port(host_port)?;
    if path.contains('/') {
        return Err("the URL's path is more than a database name; write a `/` in the name as `%2F`".to_owned());
    }
    let database = decode(path)?;
    Ok(Target {
        address: format!("{http}://{host}:{}/", port.unwrap_or(default_port)),
        user: (!user.is_empty()).then_some(user),
        password,
        database: (!database.is_empty()).then_some(database),
    })
}

/// The host as the address writes it (an IPv6 one keeps its brackets) and the port. Only the
/// characters of a host name or an IP address pass, so nothing in it can change the address.
fn host_and_port(text: &str) -> Result<(&str, Option<u16>), String> {
    let (host, port) = if text.starts_with('[') {
        let end = text.find(']').ok_or("the URL's IPv6 host is missing its `]`")?;
        let (host, after) = text.split_at(end + 1);
        match after {
            "" => (host, None),
            _ => (host, Some(after.strip_prefix(':').ok_or("the URL's port is malformed")?)),
        }
    } else {
        text.split_once(':')
            .map_or((text, None), |(host, port)| (host, Some(port)))
    };
    let valid = match host.strip_prefix('[').and_then(|host| host.strip_suffix(']')) {
        Some(address) => address.parse::<std::net::Ipv6Addr>().is_ok(),
        None => {
            !host.is_empty()
                && host
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        }
    };
    if !valid {
        return Err("the URL has no valid host".to_owned());
    }
    let port = match port {
        None | Some("") => None,
        Some(port) => match port.parse::<u16>() {
            Ok(port) if port != 0 => Some(port),
            _ => return Err("the URL's port is not a number from 1 to 65535".to_owned()),
        },
    };
    Ok((host, port))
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
                .filter(|hex| hex.iter().all(u8::is_ascii_hexdigit))
                .and_then(|hex| std::str::from_utf8(hex).ok())
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                .ok_or("the URL has a `%` that is not followed by two hex digits")?;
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
    fn each_scheme_has_its_transport_and_port() {
        let target = parse("clickhouse://hermione:crookshanks@db.example.com/hogwarts").unwrap();
        assert_eq!(target.address, "http://db.example.com:8123/");
        assert_eq!(target.user.as_deref(), Some("hermione"));
        assert_eq!(target.password.as_deref(), Some("crookshanks"));
        assert_eq!(target.database.as_deref(), Some("hogwarts"));
        let target = parse("ClickHouses://[::1]:9443").unwrap();
        assert_eq!(target.address, "https://[::1]:9443/");
        assert!(target.user.is_none() && target.password.is_none() && target.database.is_none());
        assert_eq!(parse("clickhouses://localhost/").unwrap().address, "https://localhost:8443/");
    }

    #[test]
    fn the_login_and_the_database_are_percent_decoded() {
        let target =
            parse("clickhouse://harry%40hogwarts:p%40ss%3Aw%2Ford@localhost/Order%20of%20the%20Phoenix").unwrap();
        assert_eq!(target.user.as_deref(), Some("harry@hogwarts"));
        assert_eq!(target.password.as_deref(), Some("p@ss:w/ord"));
        assert_eq!(target.database.as_deref(), Some("Order of the Phoenix"));
    }

    #[test]
    fn a_bad_url_is_refused_without_repeating_it() {
        for bad in [
            "crookshanks",
            "postgres://harry:crookshanks@localhost/db",
            "clickhouse://harry:crookshanks@/db",
            "clickhouse://harry:crookshanks@localhost:0/db",
            "clickhouse://harry:crookshanks@localhost:abc/db",
            "clickhouse://harry:crookshanks@localhost:81:82/db",
            "clickhouse://harry:crookshanks@[::1/db",
            "clickhouse://harry:crookshanks@[evil]/db",
            "clickhouse://harry:crookshanks@local host/db",
            "clickhouse://harry:crookshanks@local%2Fhost/db",
            "clickhouse://harry:crookshanks%zz@localhost/db",
            "clickhouse://harry:crookshanks%+1@localhost/db",
            "clickhouse://harry@localhost/db?password=crookshanks",
            "clickhouse://harry@localhost/db#crookshanks",
            "clickhouse://:crookshanks@localhost/db",
            "clickhouse://harry:crookshanks@localhost/db/owls",
        ] {
            let error = parse(bad).err().unwrap_or_else(|| panic!("{bad} must be refused"));
            assert!(!error.contains("crookshanks"), "{bad}: {error}");
        }
    }
}
