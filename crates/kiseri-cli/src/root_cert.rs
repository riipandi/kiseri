//! The private root CA a database URL names with `sslrootcert`: read once, with the parameter
//! taken out of the URL so the driver never sees it.

use std::fs;
use std::path::{Path, PathBuf};

use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject;

use crate::error::CliError;
use crate::url::percent_decode;

/// The certificates of one `sslrootcert` file.
#[derive(Debug)]
pub(crate) struct RootCerts {
    /// Where they were read from, for an error message.
    #[cfg_attr(not(feature = "postgres"), allow(dead_code))]
    pub(crate) path: PathBuf,
    /// The file as read, for a driver that takes PEM text.
    #[cfg_attr(not(feature = "mysql"), allow(dead_code))]
    pub(crate) pem: Vec<u8>,
    /// Its certificates, for a driver that takes parsed ones.
    #[cfg_attr(not(feature = "postgres"), allow(dead_code))]
    pub(crate) certificates: Vec<CertificateDer<'static>>,
}

/// The URL without its `sslrootcert` parameter, and the file it named: a relative path resolves
/// against `base`, the config directory. A file that cannot be read, is not PEM, or holds no
/// certificate is an error that names the path and never the URL, which can hold a password.
pub(crate) fn take(url: &str, base: &Path) -> Result<(Option<RootCerts>, String), CliError> {
    let url = url.trim();
    let Some((head, query)) = url.split_once('?') else {
        return Ok((None, url.to_owned()));
    };
    let mut path = None;
    let mut kept = Vec::new();
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if percent_decode(key) == "sslrootcert" {
            path = Some(percent_decode(value));
        } else {
            kept.push(pair);
        }
    }
    let Some(path) = path else {
        return Ok((None, url.to_owned()));
    };
    let rest = if kept.is_empty() {
        head.to_owned()
    } else {
        format!("{head}?{}", kept.join("&"))
    };
    Ok((Some(read(&path, base)?), rest))
}

fn read(path: &str, base: &Path) -> Result<RootCerts, CliError> {
    if path.is_empty() {
        return Err(CliError::config(
            "sslrootcert is empty: name the PEM file of the root certificate",
        ));
    }
    let path = base.join(path);
    let pem = fs::read(&path)
        .map_err(|error| CliError::io(format!("cannot read the root certificate {}", path.display()), error))?;
    let certificates = CertificateDer::pem_slice_iter(&pem)
        .collect::<Result<Vec<_>, _>>()
        // The parser's message can quote a line of the file, which may not be a certificate at all.
        .map_err(|_| CliError::config(format!("{} is not a valid PEM file", path.display())))?;
    if certificates.is_empty() {
        return Err(CliError::config(format!(
            "{} holds no certificate: sslrootcert names a PEM file with `BEGIN CERTIFICATE` blocks",
            path.display()
        )));
    }
    Ok(RootCerts {
        path,
        pem,
        certificates,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A self-signed certificate (`CN=Hogwarts Root`), used only as PEM text here.
    pub(crate) const PEM: &str = "-----BEGIN CERTIFICATE-----\nMIIBZzCCAQygAwIBAgIUevccCowZMmkkz9xQiYygz7VF3fQwCgYIKoZIzj0EAwIw\nGDEWMBQGA1UEAwwNSG9nd2FydHMgUm9vdDAgFw0yNjEyMjAyMDM4NTlaGA8yMTI2\nMTEyNjIwMzg1OVowGDEWMBQGA1UEAwwNSG9nd2FydHMgUm9vdDBZMBMGByqGSM49\nAgEGCCqGSM49AwEHA0IABLO4Zf9TO1/tHdjMLxs4uli36jZ/2E8DG/Gh/iKEkTR8\ng1byCi2TI5HhVTN8p/hwpGJrIu1w0sqYIMZDy77aQ0qjMjAwMB0GA1UdDgQWBBTC\n36gOBvH0S+PGvOz4jSjtNWZPyDAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49BAMC\nA0kAMEYCIQCqEu0OBWle9+yh0DkawzkdWx2xeFQTQGuxD0a1proqKQIhAPTwobWD\nYG8BhBlIo2C4zB5TTDKKjoA7cGtYhls9ufM3\n-----END CERTIFICATE-----\n";

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kiseri-root-cert-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_url_without_the_parameter_comes_back_unchanged() {
        for url in [
            "postgres://harry@db/hogwarts",
            "postgres://harry@db/hogwarts?sslmode=require",
        ] {
            let (roots, rest) = take(url, Path::new("/nowhere")).unwrap();
            assert!(roots.is_none());
            assert_eq!(rest, url);
        }
    }

    #[test]
    fn the_file_is_read_and_the_parameter_taken_out_in_any_position() {
        let dir = scratch("read");
        fs::write(dir.join("ca.pem"), PEM).unwrap();
        for (url, rest) in [
            ("postgres://h/db?sslrootcert=ca.pem", "postgres://h/db"),
            (
                "postgres://h/db?sslmode=verify-ca&sslrootcert=ca.pem&application_name=wand",
                "postgres://h/db?sslmode=verify-ca&application_name=wand",
            ),
            (
                "postgres://h/db?sslrootcert=ca.pem&sslmode=verify-ca",
                "postgres://h/db?sslmode=verify-ca",
            ),
            ("postgres://h/db?sslrootc%65rt=ca%2Epem", "postgres://h/db"),
        ] {
            let (roots, kept) = take(url, &dir).unwrap();
            let roots = roots.unwrap();
            assert_eq!(kept, rest);
            assert_eq!(roots.certificates.len(), 1);
            assert_eq!(roots.pem, PEM.as_bytes());
            assert_eq!(roots.path, dir.join("ca.pem"));
        }
    }

    #[test]
    fn an_absolute_path_is_used_as_written() {
        let dir = scratch("absolute");
        let file = dir.join("ca.pem");
        fs::write(&file, PEM).unwrap();
        let url = format!("mysql://h/db?sslrootcert={}", file.display());
        let (roots, _) = take(&url, Path::new("/nowhere")).unwrap();
        assert_eq!(roots.unwrap().path, file);
    }

    #[test]
    fn an_unreadable_empty_or_certificate_less_file_names_the_path_and_not_the_password() {
        let dir = scratch("bad");
        fs::write(dir.join("empty.pem"), "").unwrap();
        fs::write(
            dir.join("key.pem"),
            "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n",
        )
        .unwrap();
        fs::write(
            dir.join("broken.pem"),
            "-----BEGIN CERTIFICATE-----\n!!!!\n-----END CERTIFICATE-----\n",
        )
        .unwrap();
        fs::write(dir.join("marker.pem"), "-----BEGIN CERTIFICATE\nSECRETLINE\n").unwrap();
        for name in ["missing.pem", "empty.pem", "key.pem", "broken.pem", "marker.pem", ""] {
            let url = format!("postgres://harry:SECRETPW@db.example.com/hogwarts?sslrootcert={name}");
            let shown = take(&url, &dir).unwrap_err().to_string();
            assert!(
                !shown.contains("SECRETPW") && !shown.contains("harry") && !shown.contains("SECRETLINE"),
                "{shown}"
            );
            if !name.is_empty() {
                assert!(shown.contains(name), "{shown}");
            }
        }
    }
}
