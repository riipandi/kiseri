//! The Rust type a column's database type maps to, per database.

use crate::session::Engine;

/// A crate feature (and the crate beside it) that a mapped type needs in the user's project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Feature {
    Json,
    Uuid,
    Jiff,
}

impl Feature {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Uuid => "uuid",
            Self::Jiff => "jiff",
        }
    }

    /// The crate the generated code names.
    pub(crate) fn krate(self) -> &'static str {
        match self {
            Self::Json => "serde_json",
            Self::Uuid => "uuid",
            Self::Jiff => "jiff",
        }
    }
}

/// A Rust type written as the generated file spells it, and the feature it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mapped {
    pub(crate) ty: &'static str,
    pub(crate) feature: Option<Feature>,
}

const fn plain(ty: &'static str) -> Option<Mapped> {
    Some(Mapped { ty, feature: None })
}

const fn with(ty: &'static str, feature: Feature) -> Option<Mapped> {
    Some(Mapped {
        ty,
        feature: Some(feature),
    })
}

/// The mapping of `data_type` (as the introspector reports it) on `engine`, or `None` when the
/// type has no Rust type that reads it, which the generated file spells `kiseri::Value`.
pub(crate) fn map(engine: Engine, data_type: &str, data_type_schema: Option<&str>) -> Option<Mapped> {
    match engine {
        Engine::Postgres => postgres(data_type, data_type_schema),
        Engine::Sqlite => sqlite(data_type),
        // Every MySQL, SQL Server, ClickHouse, or DuckDB column is spelled `kiseri::Value` until a mapping exists.
        Engine::Mysql | Engine::Mssql | Engine::Clickhouse | Engine::Duckdb => None,
    }
}

/// `data_type` is the `pg_type` name. A type of the same name in another schema (an enum, a domain)
/// is not the built-in one.
fn postgres(data_type: &str, schema: Option<&str>) -> Option<Mapped> {
    if schema.is_some_and(|schema| schema != "pg_catalog") {
        return None;
    }
    match data_type {
        "bool" => plain("bool"),
        "int2" => plain("i16"),
        "int4" => plain("i32"),
        "int8" => plain("i64"),
        "oid" => plain("u32"),
        "float4" | "float8" => plain("f64"),
        // The driver reads a `numeric` as its exact decimal text.
        "numeric" => plain("String"),
        "text" | "varchar" | "bpchar" | "name" => plain("String"),
        "bytea" => plain("Vec<u8>"),
        "json" | "jsonb" => with("serde_json::Value", Feature::Json),
        "uuid" => with("uuid::Uuid", Feature::Uuid),
        "date" => with("jiff::civil::Date", Feature::Jiff),
        "time" => with("jiff::civil::Time", Feature::Jiff),
        "timestamp" => with("jiff::civil::DateTime", Feature::Jiff),
        "timestamptz" => with("jiff::Timestamp", Feature::Jiff),
        _ => None,
    }
}

/// `data_type` is the declared type text. A few common names come first; the rest follow SQLite's
/// own affinity rules (<https://www.sqlite.org/datatype3.html>), in their order.
fn sqlite(data_type: &str) -> Option<Mapped> {
    let declared = data_type
        .split('(')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    match declared.as_str() {
        "BOOLEAN" | "BOOL" => return plain("bool"),
        "JSON" | "JSONB" => return with("serde_json::Value", Feature::Json),
        "UUID" => return with("uuid::Uuid", Feature::Uuid),
        "DATE" => return with("jiff::civil::Date", Feature::Jiff),
        "TIME" => return with("jiff::civil::Time", Feature::Jiff),
        "DATETIME" | "TIMESTAMP" => return with("jiff::civil::DateTime", Feature::Jiff),
        _ => {}
    }
    let has = |needle: &str| declared.contains(needle);
    if has("INT") {
        plain("i64")
    } else if has("CHAR") || has("CLOB") || has("TEXT") {
        plain("String")
    } else if has("BLOB") {
        plain("Vec<u8>")
    } else if has("REAL") || has("FLOA") || has("DOUB") {
        plain("f64")
    } else {
        // No declared type (an expression column of a view) or NUMERIC affinity, which stores
        // an integer, a real, or text depending on the value.
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pg(data_type: &str) -> Option<&'static str> {
        map(Engine::Postgres, data_type, Some("pg_catalog")).map(|mapped| mapped.ty)
    }

    fn lite(data_type: &str) -> Option<&'static str> {
        map(Engine::Sqlite, data_type, None).map(|mapped| mapped.ty)
    }

    #[test]
    fn postgres_types_map_to_what_the_driver_decodes() {
        for (data_type, ty) in [
            ("bool", "bool"),
            ("int2", "i16"),
            ("int4", "i32"),
            ("int8", "i64"),
            ("oid", "u32"),
            ("float4", "f64"),
            ("float8", "f64"),
            ("numeric", "String"),
            ("text", "String"),
            ("varchar", "String"),
            ("bpchar", "String"),
            ("name", "String"),
            ("bytea", "Vec<u8>"),
            ("json", "serde_json::Value"),
            ("jsonb", "serde_json::Value"),
            ("uuid", "uuid::Uuid"),
            ("date", "jiff::civil::Date"),
            ("time", "jiff::civil::Time"),
            ("timestamp", "jiff::civil::DateTime"),
            ("timestamptz", "jiff::Timestamp"),
        ] {
            assert_eq!(pg(data_type), Some(ty), "{data_type}");
        }
    }

    #[test]
    fn a_postgres_type_without_a_value_is_unmapped() {
        for data_type in [
            "interval",
            "_int4",
            "inet",
            "money",
            "timetz",
            "tsvector",
            "hogwarts_house",
        ] {
            assert_eq!(pg(data_type), None, "{data_type}");
        }
    }

    #[test]
    fn a_user_type_named_like_a_builtin_is_not_the_builtin() {
        assert_eq!(map(Engine::Postgres, "text", Some("hogwarts")), None);
        assert_eq!(map(Engine::Postgres, "int4", Some("pg_catalog")).map(|m| m.ty), Some("i32"));
        assert!(map(Engine::Postgres, "int4", None).is_some());
    }

    #[test]
    fn features_follow_the_type() {
        let feature = |data_type| map(Engine::Postgres, data_type, None).and_then(|mapped| mapped.feature);
        assert_eq!(feature("jsonb"), Some(Feature::Json));
        assert_eq!(feature("uuid"), Some(Feature::Uuid));
        assert_eq!(feature("timestamptz"), Some(Feature::Jiff));
        assert_eq!(feature("int4"), None);
    }

    #[test]
    fn sqlite_names_and_affinities_map() {
        for (data_type, ty) in [
            ("integer", "i64"),
            ("INT", "i64"),
            ("bigint", "i64"),
            ("UNSIGNED BIG INT", "i64"),
            ("text", "String"),
            ("varchar(255)", "String"),
            ("NATIVE CHARACTER(70)", "String"),
            ("clob", "String"),
            ("blob", "Vec<u8>"),
            ("real", "f64"),
            ("double precision", "f64"),
            ("float", "f64"),
            ("boolean", "bool"),
            ("Boolean", "bool"),
            ("json", "serde_json::Value"),
            ("uuid", "uuid::Uuid"),
            ("date", "jiff::civil::Date"),
            ("time", "jiff::civil::Time"),
            ("datetime", "jiff::civil::DateTime"),
            ("timestamp", "jiff::civil::DateTime"),
        ] {
            assert_eq!(lite(data_type), Some(ty), "{data_type}");
        }
    }

    #[test]
    fn sqlite_numeric_affinity_and_no_type_are_unmapped() {
        for data_type in ["", "numeric", "decimal(10, 2)", "mana"] {
            assert_eq!(lite(data_type), None, "{data_type:?}");
        }
    }
}
