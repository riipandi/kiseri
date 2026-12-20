/// The server family a compiler, adapter, or introspector is written for. MariaDB differs from MySQL
/// in what it accepts (`returning`, `if exists` on an index) and in what its catalog reports, so
/// each of the three holds one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Flavor {
    #[default]
    Mysql,
    // Built by the MariaDB dialect, which is not public yet; the unit tests build it.
    #[allow(dead_code)]
    Mariadb,
}
