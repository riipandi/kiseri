//! The TLS a Postgres URL asks for: what its `sslmode` means, and the connector that does it.
//!
//! `tokio-postgres` reads `disable`, `prefer`, and `require` itself and leaves the certificate
//! check to the connector it is given; it does not know `verify-full`, which this module reads
//! and writes to the driver as `require`.

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::error::CliError;
use crate::url::percent_decode;

/// What `sslmode` asks for, with libpq's meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SslMode {
    /// No TLS.
    Disable,
    /// TLS when the server offers it, plain otherwise; the certificate is not checked. The mode
    /// when the URL has no `sslmode`, as in libpq.
    Prefer,
    /// TLS or no connection; the certificate is not checked.
    Require,
    /// TLS or no connection; the certificate must chain to a Mozilla root and name the host.
    VerifyFull,
}

/// The mode the URL's `sslmode` names and the URL to hand the driver: the same one, except that
/// `verify-full` is written as `require`. `allow`, `verify-ca`, and any other value are refused,
/// so a stricter mode is never run as a looser one.
pub(crate) fn read(url: &str) -> Result<(SslMode, String), CliError> {
    let url = url.trim();
    let Some((head, query)) = url.split_once('?') else {
        return Ok((SslMode::Prefer, url.to_owned()));
    };
    let mut mode = None;
    let mut pairs = Vec::new();
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if percent_decode(key) != "sslmode" {
            pairs.push(pair.to_owned());
            continue;
        }
        let value = percent_decode(value);
        mode = Some(match value.as_str() {
            "disable" => SslMode::Disable,
            "prefer" => SslMode::Prefer,
            "require" => SslMode::Require,
            "verify-full" => SslMode::VerifyFull,
            other => {
                return Err(CliError::config(format!(
                    "sslmode {other:?} is not supported: use `disable`, `prefer`, `require`, or `verify-full` (`allow` and `verify-ca` are not supported)"
                )));
            }
        });
        pairs.push(if mode == Some(SslMode::VerifyFull) {
            "sslmode=require".to_owned()
        } else {
            pair.to_owned()
        });
    }
    Ok((mode.unwrap_or(SslMode::Prefer), format!("{head}?{}", pairs.join("&"))))
}

/// The connector for `mode`, or none when the connection stays in the clear.
pub(crate) fn connector(mode: SslMode) -> Result<Option<MakeRustlsConnect>, CliError> {
    if mode == SslMode::Disable {
        return Ok(None);
    }
    // The provider is passed in, not installed process-wide, so nothing else in the process changes.
    // `ring` is the provider of `kiseri-mysql`'s TLS stack too; rustls marks it deprecated only
    // because it has no post-quantum key exchange, which Postgres servers do not ask for.
    #[allow(deprecated)]
    let provider = Arc::new(ring::default_provider());
    let builder = ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .map_err(|error| CliError::config(format!("cannot set up TLS: {error}")))?;
    let config = if mode == SslMode::VerifyFull {
        let roots = RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        builder.with_root_certificates(roots).with_no_client_auth()
    } else {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
            .with_no_client_auth()
    };
    Ok(Some(MakeRustlsConnect::new(config)))
}

/// Accepts every certificate, which is what libpq's `require` and `prefer` do: the link is
/// encrypted and the server is not authenticated. The handshake signatures are still checked, so
/// the peer must hold the key of the certificate it sent.
#[derive(Debug)]
struct AnyCertificate(Arc<CryptoProvider>);

impl ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode_of(url: &str) -> SslMode {
        read(url).unwrap().0
    }

    #[test]
    fn no_sslmode_is_prefer_as_in_libpq() {
        for url in [
            "postgres://harry@localhost/hogwarts",
            "postgres://harry@localhost/hogwarts?application_name=wand",
        ] {
            let (mode, driver_url) = read(url).unwrap();
            assert_eq!(mode, SslMode::Prefer);
            assert!(driver_url.starts_with("postgres://harry@localhost/hogwarts"), "{driver_url}");
        }
    }

    #[test]
    fn each_supported_value_is_read_and_the_url_keeps_its_other_parameters() {
        for (value, mode) in [
            ("disable", SslMode::Disable),
            ("prefer", SslMode::Prefer),
            ("require", SslMode::Require),
            ("verify-full", SslMode::VerifyFull),
        ] {
            let url = format!(
                "postgres://harry:horcrux@db.example.com/hogwarts?application_name=wand&sslmode={value}&connect_timeout=3"
            );
            let (read_mode, driver_url) = read(&url).unwrap();
            assert_eq!(read_mode, mode);
            let expected = if mode == SslMode::VerifyFull { "require" } else { value };
            assert_eq!(
                driver_url,
                format!(
                    "postgres://harry:horcrux@db.example.com/hogwarts?application_name=wand&sslmode={expected}&connect_timeout=3"
                )
            );
        }
    }

    #[test]
    fn an_encoded_key_or_value_is_read_as_the_driver_reads_it() {
        assert_eq!(mode_of("postgres://h/db?sslm%6Fde=disable"), SslMode::Disable);
        assert_eq!(mode_of("postgres://h/db?sslmode=verify%2Dfull"), SslMode::VerifyFull);
        assert_eq!(
            read("postgres://h/db?sslmode=verify%2Dfull").unwrap().1,
            "postgres://h/db?sslmode=require"
        );
    }

    #[test]
    fn allow_verify_ca_and_unknown_values_are_refused_without_the_url() {
        for value in ["allow", "verify-ca", "REQUIRE", "", "on"] {
            let url = format!("postgres://harry:SECRETPW@db.example.com/hogwarts?sslmode={value}");
            let shown = read(&url).unwrap_err().to_string();
            assert!(shown.contains("not supported") && shown.contains("verify-full"), "{shown}");
            assert!(!shown.contains("SECRETPW") && !shown.contains("harry"), "{shown}");
        }
    }

    #[test]
    fn disable_has_no_connector_and_the_other_modes_do() {
        assert!(connector(SslMode::Disable).unwrap().is_none());
        for mode in [SslMode::Prefer, SslMode::Require, SslMode::VerifyFull] {
            assert!(connector(mode).unwrap().is_some(), "{mode:?}");
        }
    }
}
