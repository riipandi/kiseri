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
}
