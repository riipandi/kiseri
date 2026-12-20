//! The TLS a Postgres URL asks for: what its `sslmode` and `sslrootcert` mean, and the connector
//! that does it.
//!
//! `tokio-postgres` reads `disable`, `prefer`, and `require` itself and leaves the certificate
//! check to the connector it is given; it does not know `verify-ca` or `verify-full`, which this
//! module reads and writes to the driver as `require`, and it does not know `sslrootcert`, which
//! [`prepare`] takes out of the URL.

use std::path::Path;
use std::sync::Arc;

use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::error::CliError;
use crate::root_cert::{self, RootCerts};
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
    /// TLS or no connection; the certificate must chain to a Mozilla root or to the `sslrootcert`
    /// file. The host name is not checked.
    VerifyCa,
    /// `VerifyCa`, and the certificate must name the host.
    VerifyFull,
}

impl SslMode {
    fn verifies(self) -> bool {
        matches!(self, Self::VerifyCa | Self::VerifyFull)
    }
}

/// A Postgres URL read for TLS: the mode, the URL to hand the driver, and the private roots.
pub(crate) struct Tls {
    pub(crate) mode: SslMode,
    pub(crate) url: String,
    pub(crate) roots: Option<RootCerts>,
}

/// Takes `sslrootcert` out of `url` (reading its file, a relative path against `base`) and reads
/// `sslmode`. The file counts only for a mode that checks the certificate: with any other the
/// chain would go unchecked while the URL looks as if it were, so that is an error.
pub(crate) fn prepare(url: &str, base: &Path) -> Result<Tls, CliError> {
    let (roots, url) = root_cert::take(url, base)?;
    let (mode, url) = read(&url)?;
    if roots.is_some() && !mode.verifies() {
        return Err(CliError::config(
            "sslrootcert needs `sslmode=verify-ca` or `sslmode=verify-full`: with any other mode the certificate is not checked",
        ));
    }
    Ok(Tls { mode, url, roots })
}

/// The mode the URL's `sslmode` names and the URL to hand the driver: the same one, except that
/// `verify-ca` and `verify-full` are written as `require`. `allow` and any other value are
/// refused, so a stricter mode is never run as a looser one.
fn read(url: &str) -> Result<(SslMode, String), CliError> {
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
            "verify-ca" => SslMode::VerifyCa,
            "verify-full" => SslMode::VerifyFull,
            other => {
                return Err(CliError::config(format!(
                    "sslmode {other:?} is not supported: use `disable`, `prefer`, `require`, `verify-ca`, or `verify-full` (`allow` is not supported)"
                )));
            }
        });
        pairs.push(if mode.is_some_and(SslMode::verifies) {
            "sslmode=require".to_owned()
        } else {
            pair.to_owned()
        });
    }
    Ok((mode.unwrap_or(SslMode::Prefer), format!("{head}?{}", pairs.join("&"))))
}

/// The connector for `mode`, or none when the connection stays in the clear. The modes that check
/// the certificate trust the Mozilla roots and, when given, the certificates of `roots`.
pub(crate) fn connector(mode: SslMode, roots: Option<&RootCerts>) -> Result<Option<MakeRustlsConnect>, CliError> {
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
    let config = if mode.verifies() {
        let mut store = RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        if let Some(roots) = roots {
            for root in &roots.certificates {
                store.add(root.clone()).map_err(|error| {
                    CliError::config(format!(
                        "{} holds a certificate TLS cannot use as a root: {error}",
                        roots.path.display()
                    ))
                })?;
            }
        }
        if mode == SslMode::VerifyFull {
            builder.with_root_certificates(store).with_no_client_auth()
        } else {
            let verifier = WebPkiServerVerifier::builder_with_provider(Arc::new(store), provider)
                .build()
                .map_err(|error| CliError::config(format!("cannot set up TLS: {error}")))?;
            builder
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(ChainOnly(verifier)))
                .with_no_client_auth()
        }
    } else {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
            .with_no_client_auth()
    };
    Ok(Some(MakeRustlsConnect::new(config)))
}

/// The check of `verify-ca`: the chain, the validity dates, and the signatures, as for any
/// certificate, and not the host name. The chain is checked first, so a name mismatch is the only
/// error let through.
#[derive(Debug)]
struct ChainOnly(Arc<WebPkiServerVerifier>);

impl ServerCertVerifier for ChainOnly {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        match self
            .0
            .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
        {
            Err(Error::InvalidCertificate(
                CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
            )) => Ok(ServerCertVerified::assertion()),
            other => other,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.0.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.0.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.supported_verify_schemes()
    }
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
            ("verify-ca", SslMode::VerifyCa),
            ("verify-full", SslMode::VerifyFull),
        ] {
            let url = format!(
                "postgres://harry:horcrux@db.example.com/hogwarts?application_name=wand&sslmode={value}&connect_timeout=3"
            );
            let (read_mode, driver_url) = read(&url).unwrap();
            assert_eq!(read_mode, mode);
            let expected = if mode.verifies() { "require" } else { value };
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
    fn allow_and_unknown_values_are_refused_without_the_url() {
        for value in ["allow", "REQUIRE", "", "on"] {
            let url = format!("postgres://harry:SECRETPW@db.example.com/hogwarts?sslmode={value}");
            let shown = read(&url).unwrap_err().to_string();
            assert!(shown.contains("not supported") && shown.contains("verify-ca"), "{shown}");
            assert!(!shown.contains("SECRETPW") && !shown.contains("harry"), "{shown}");
        }
    }

    #[test]
    fn disable_has_no_connector_and_the_other_modes_do() {
        assert!(connector(SslMode::Disable, None).unwrap().is_none());
        for mode in [
            SslMode::Prefer,
            SslMode::Require,
            SslMode::VerifyCa,
            SslMode::VerifyFull,
        ] {
            assert!(connector(mode, None).unwrap().is_some(), "{mode:?}");
        }
    }

    #[test]
    fn a_root_file_goes_with_a_verifying_mode_only() {
        let dir = std::env::temp_dir().join(format!("kiseri-tls-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ca.pem"), crate::root_cert::tests::PEM).unwrap();
        for (mode, ok) in [
            ("disable", false),
            ("prefer", false),
            ("require", false),
            ("verify-ca", true),
            ("verify-full", true),
        ] {
            let url = format!("postgres://harry:SECRETPW@db.example.com/hogwarts?sslmode={mode}&sslrootcert=ca.pem");
            match prepare(&url, &dir) {
                Ok(tls) => {
                    assert!(ok, "{mode}");
                    assert!(tls.roots.is_some());
                    assert_eq!(tls.url, "postgres://harry:SECRETPW@db.example.com/hogwarts?sslmode=require");
                    assert!(connector(tls.mode, tls.roots.as_ref()).unwrap().is_some());
                }
                Err(error) => {
                    assert!(!ok, "{mode}");
                    let shown = error.to_string();
                    assert!(shown.contains("verify-ca") && !shown.contains("SECRETPW"), "{shown}");
                }
            }
        }
        // No file with a verifying mode is the Mozilla roots alone.
        let tls = prepare("postgres://h/db?sslmode=verify-ca", &dir).unwrap();
        assert!(tls.roots.is_none());
    }
}
