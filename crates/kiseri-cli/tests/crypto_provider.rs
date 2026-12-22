//! A build with both the MySQL and the SQL Server driver holds two rustls crypto providers
//! (`ring` for `mysql_async`, `aws-lc-rs` for `tiberius`), and rustls then has no default of its
//! own: its first `ClientConfig::builder()` panics. `mysql_async` calls that builder, so the
//! MySQL driver must settle the default before it connects.

#![cfg(all(feature = "mysql", feature = "mssql"))]

use kiseri_mysql::MysqlDriver;

#[tokio::test]
async fn a_tls_mysql_driver_leaves_rustls_a_default_provider_when_both_drivers_are_linked() {
    let url = "mysql://hermione:crookshanks@db.example.com/hogwarts?require_ssl=true";
    MysqlDriver::builder(url).build().unwrap();
    // `mysql_async` builds its TLS configuration with this call; it panics without a default.
    #[allow(deprecated)]
    rustls::ClientConfig::builder();
}
