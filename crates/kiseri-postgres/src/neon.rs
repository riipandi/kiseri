//! What the driver knows about Neon: which hosts are Neon's, which of them are its pooler, and the
//! TLS connector for them.

use std::sync::{Arc, Mutex};

use kiseri::driver::BoxFuture;
use kiseri::{Error, Result};
use rustls::crypto::ring;
use rustls::{ClientConfig, RootCertStore};
use tokio_postgres::config::{Host, SslMode};
use tokio_postgres::{CancelToken, Client as PgClient, Config};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::pool::{Connect, ConnectError, Plain, Tls};
use crate::runtime::Socket;

/// Whether `host` is a name under `neon.tech`.
fn is_neon(host: &str) -> bool {
    host.trim_end_matches('.').to_ascii_lowercase().ends_with(".neon.tech")
}

/// Whether `host` is one of Neon's pooled endpoints, PgBouncer in transaction mode: its first label
/// is the endpoint's id with `-pooler` at the end.
fn is_neon_pooler(host: &str) -> bool {
    is_neon(host)
        && host
            .split('.')
            .next()
            .is_some_and(|label| label.to_ascii_lowercase().ends_with("-pooler"))
}

fn any_host(config: &Config, check: fn(&str) -> bool) -> bool {
    config
        .get_hosts()
        .iter()
        .any(|host| matches!(host, Host::Tcp(name) if check(name)))
}

/// Whether one of the servers in `config` is Neon's.
pub(crate) fn names_neon(config: &Config) -> bool {
    any_host(config, is_neon)
}

/// Whether one of the servers in `config` is a Neon pooler. One is enough: the pooler setting is
/// safe on a direct connection, and leaving it off is not safe on a pooled one.
pub(crate) fn names_a_pooler(config: &Config) -> bool {
    any_host(config, is_neon_pooler)
}

/// TLS for the hosts under `neon.tech`, checked against the Mozilla roots and the host name; a
/// connection string that names another host next to them gets a plain connection there, as without
/// the `neon` feature.
pub(crate) struct NeonTls(Tls<MakeRustlsConnect>);

impl NeonTls {
    pub(crate) fn new() -> Result<Self> {
        // The provider is passed in, not installed process-wide, so nothing else in the process
        // changes. rustls marks `ring` deprecated only because it has no post-quantum key exchange.
        #[allow(deprecated)]
        let provider = Arc::new(ring::default_provider());
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|error| Error::Driver(Arc::new(error)))?
            .with_root_certificates(RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            })
            .with_no_client_auth();
        Ok(Self(Tls(Mutex::new(MakeRustlsConnect::new(config)))))
    }
}

impl Connect for NeonTls {
    fn connect<'a>(
        &'a self,
        config: &'a Config,
        server_name: &'a str,
        socket: Socket,
    ) -> BoxFuture<'a, std::result::Result<(PgClient, BoxFuture<'static, ()>), ConnectError>> {
        if !is_neon(server_name) {
            return Plain.connect(config, server_name, socket);
        }
        Box::pin(async move {
            // `prefer`, the default, would send the login in the clear to a server that says it has
            // no TLS.
            let mut config = config.clone();
            config.ssl_mode(SslMode::Require);
            self.0.connect(&config, server_name, socket).await
        })
    }

    fn cancel<'a>(
        &'a self,
        token: CancelToken,
        server_name: &'a str,
        socket: Socket,
    ) -> BoxFuture<'a, std::result::Result<(), ConnectError>> {
        // The token carries the `sslmode` its connection was opened with.
        if is_neon(server_name) {
            self.0.cancel(token, server_name, socket)
        } else {
            Plain.cancel(token, server_name, socket)
        }
    }
}

#[cfg(test)]
mod tests;
