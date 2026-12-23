//! The shape of `kiseri.toml` and the text `kiseri init` writes.

use serde::Deserialize;

/// How `migration:create` versions a new file.
///
/// Since v0.1.0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Naming {
    /// An eight-digit sequence number: `00000001_create_wizard_table.sql`.
    ///
    /// Since v0.1.0.
    #[default]
    Sequential,
    /// A UTC `YYYYMMDDHHMMSS` timestamp.
    ///
    /// Since v0.1.0.
    Timestamp,
}

/// `kiseri.toml` as written. An unknown key is an error, so a typo never falls back to a default.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Config {
    pub(crate) database_url: Option<String>,
    pub(crate) transaction_pooler: Option<bool>,
    pub(crate) migrations: MigrationsConfig,
    pub(crate) seeds: SeedsConfig,
    pub(crate) schema: SchemaConfig,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct MigrationsConfig {
    pub(crate) dir: Option<String>,
    pub(crate) table: Option<String>,
    pub(crate) naming: Naming,
    pub(crate) allow_unordered: bool,
    pub(crate) runner: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct SeedsConfig {
    pub(crate) dir: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct SchemaConfig {
    pub(crate) output: Option<String>,
}

impl Config {
    /// Parses `text`. The error holds the line and the kind of the parser's message, cut before the
    /// first quote or backtick, because the parser quotes the offending value and that could be
    /// the connection URL.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|error| {
            let line = error
                .span()
                .map_or(0, |span| text[..span.start.min(text.len())].matches('\n').count() + 1);
            let kind = error
                .message()
                .split(['"', '`', '\''])
                .next()
                .unwrap_or_default()
                .trim_end_matches([' ', ',', ':']);
            let kind = kind
                .strip_suffix("expected")
                .unwrap_or(kind)
                .trim_end_matches([' ', ',', ':']);
            if line == 0 {
                kind.to_owned()
            } else {
                format!("line {line}: {kind}")
            }
        })
    }
}

/// The `kiseri.toml` that `kiseri init` writes: every key, commented out, with its default.
pub(crate) const TEMPLATE: &str = r#"# Kiseri configuration. Every key is optional; the lines below show the defaults.
# A relative path resolves against the folder holding this file.
# A value may read the environment with ${NAME}: the process environment first, then the .env beside this file.

# The database to connect to. Without it Kiseri reads DATABASE_URL from the environment or .env.
# database_url = "${DATABASE_URL}"

# Set this when that URL goes through a Postgres pooler in transaction mode, such as PgBouncer. Migrations then
# need the direct URL in --database-url, which this key does not apply to. Neon's pooled hosts need no key.
# transaction_pooler = false

# [migrations]
# dir = "migrations"
# table = "kiseri_migration"
# naming = "sequential"
# allow_unordered = false
# runner = "cargo run --bin migrate --"

# [seeds]
# dir = "seeds"

# [schema]
# output = "src/schema.rs"
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_template_is_valid_commented_and_uncommented() {
        assert!(Config::parse(TEMPLATE).is_ok());
        let live: String = TEMPLATE
            .lines()
            .map(|line| match line.strip_prefix("# ") {
                Some(rest) if rest.starts_with('[') || rest.contains(" = ") => rest,
                _ => line,
            })
            .collect::<Vec<_>>()
            .join("\n");
        let config = Config::parse(&live).unwrap();
        assert_eq!(config.database_url.as_deref(), Some("${DATABASE_URL}"));
        assert_eq!(config.transaction_pooler, Some(false));
        assert_eq!(config.migrations.dir.as_deref(), Some("migrations"));
        assert_eq!(config.migrations.table.as_deref(), Some("kiseri_migration"));
        assert_eq!(config.migrations.naming, Naming::Sequential);
        assert!(!config.migrations.allow_unordered);
        assert_eq!(config.migrations.runner.as_deref(), Some("cargo run --bin migrate --"));
        assert_eq!(config.seeds.dir.as_deref(), Some("seeds"));
        assert_eq!(config.schema.output.as_deref(), Some("src/schema.rs"));
    }

    #[test]
    fn an_unknown_key_is_an_error_at_every_level() {
        for text in [
            "databse_url = \"x\"",
            "[migrations]\ndirr = \"x\"",
            "[seeds]\nfolder = \"x\"",
            "[schema]\nfile = \"x\"",
            "[migration]\ndir = \"x\"",
        ] {
            assert!(Config::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn the_error_names_a_line_and_never_shows_the_source() {
        let error = Config::parse("database_url = \"postgres://harry:horcrux@localhost/hogwarts\"\nnaming = \"x\"")
            .unwrap_err();
        assert!(error.starts_with("line 2: "), "{error}");
        assert!(!error.contains("horcrux"));
        let error = Config::parse("database_url = 5").unwrap_err();
        assert!(error.starts_with("line 1: "), "{error}");
    }

    #[test]
    fn the_error_never_echoes_a_value() {
        for text in [
            "[migrations]\nnaming = \"postgres://harry:SECRETPW@h/db\"",
            "[migrations]\nallow_unordered = \"SECRETPW\"",
            "[migrations]\ndir = 'SECRETPW",
            "SECRETPW = 1",
            "[SECRETPW]\ndir = 1",
            "database_url = 'a\"SECRETPW\"' x",
            "[migrations]\ndir = 4\nSECRETPW",
        ] {
            let error = Config::parse(text).unwrap_err();
            assert!(!error.contains("SECRETPW"), "{text}: {error}");
            assert!(error.starts_with("line "), "{text}: {error}");
            eprintln!("{error}");
        }
    }

    #[test]
    fn naming_accepts_the_two_forms() {
        assert_eq!(
            Config::parse("[migrations]\nnaming = \"timestamp\"")
                .unwrap()
                .migrations
                .naming,
            Naming::Timestamp
        );
        assert!(Config::parse("[migrations]\nnaming = \"random\"").is_err());
    }
}
