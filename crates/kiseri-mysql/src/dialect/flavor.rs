/// The server family a compiler, adapter, or introspector is written for. MariaDB differs from MySQL
/// in what it accepts (`returning`, `if exists` on an index, `lateral`, a JSON path) and in what its
/// catalog reports, so each of the three holds one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Flavor {
    #[default]
    Mysql,
    Mariadb,
}

impl Flavor {
    #[cfg(feature = "driver")]
    /// The flavor a server's `version()` string names: MariaDB puts its own name in it.
    pub(crate) fn of_version(version: &str) -> Self {
        if version.to_ascii_lowercase().contains("mariadb") {
            Self::Mariadb
        } else {
            Self::Mysql
        }
    }

    /// The name an error or a log line gives the server.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Mysql => "MySQL",
            Self::Mariadb => "MariaDB",
        }
    }
}
