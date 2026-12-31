//! `sslmode=verify-ca` and `verify-full` against a Postgres server whose certificate a private authority
//! signed. A proxy inside the test ends the TLS connection and passes the bytes to the server of
//! `DATABASE_URL`, so the test picks the certificate and the server needs no TLS of its own.
//! Run with `just test-pg`, which sets `DATABASE_URL`. Needs `openssl` on the `PATH`.

#![cfg(feature = "postgres")]

mod common;

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use common::{Project, Run};
use rustls::crypto::ring;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};

const VALID: [&str; 2] = ["20200101000000Z", "20990101000000Z"];
const EXPIRED: [&str; 2] = ["20200101000000Z", "20200201000000Z"];

/// A certificate authority in a folder of the test's project, deleted with it.
struct Authority {
    dir: PathBuf,
}

impl Authority {
    fn new(project: &Project, name: &str) -> Self {
        project.write(
            &format!("{name}/ca.cnf"),
            "[req]\ndistinguished_name = dn\n[dn]\n\
             [root]\nbasicConstraints = critical, CA:TRUE\nkeyUsage = critical, keyCertSign\n\
             [ca]\ndefault_ca = test\n\
             [test]\ndatabase = index.txt\nserial = serial\nnew_certs_dir = .\ncertificate = root.pem\n\
             private_key = root.key\ndefault_md = sha256\npolicy = any\nunique_subject = no\n\
             [any]\ncommonName = supplied\n",
        );
        project.write(&format!("{name}/index.txt"), "");
        project.write(&format!("{name}/serial"), "01\n");
        let authority = Self {
            dir: project.dir.join(name),
        };
        authority.key("root.key");
        authority.openssl(&[
            "req",
            "-x509",
            "-new",
            "-key",
            "root.key",
            "-out",
            "root.pem",
            "-days",
            "3650",
            "-config",
            "ca.cnf",
            "-extensions",
            "root",
            "-subj",
            &format!("/CN={name}"),
        ]);
        authority
    }

    fn root(&self) -> PathBuf {
        self.dir.join("root.pem")
    }

    /// The TLS setup of a server whose certificate names `names` and is valid between two dates.
    fn server(&self, file: &str, names: &str, [from, until]: [&str; 2]) -> ServerConfig {
        let [key, csr, pem, ext] = ["key", "csr", "pem", "ext"].map(|kind| format!("{file}.{kind}"));
        self.key(&key);
        std::fs::write(self.dir.join(&ext), format!("subjectAltName = {names}\n")).unwrap();
        self.openssl(&[
            "req",
            "-new",
            "-key",
            &key,
            "-out",
            &csr,
            "-config",
            "ca.cnf",
            "-subj",
            &format!("/CN={file}"),
        ]);
        self.openssl(&[
            "ca",
            "-batch",
            "-notext",
            "-config",
            "ca.cnf",
            "-in",
            &csr,
            "-out",
            &pem,
            "-startdate",
            from,
            "-enddate",
            until,
            "-extfile",
            &ext,
        ]);
        #[allow(deprecated)]
        let provider = Arc::new(ring::default_provider());
        ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from_pem_file(self.dir.join(&pem)).unwrap()],
                PrivateKeyDer::from_pem_file(self.dir.join(&key)).unwrap(),
            )
            .unwrap()
    }

    fn key(&self, file: &str) {
        self.openssl(&["ecparam", "-genkey", "-name", "prime256v1", "-noout", "-out", file]);
    }

    fn openssl(&self, args: &[&str]) {
        let output = Command::new("openssl")
            .args(args)
            .current_dir(&self.dir)
            .stdin(Stdio::null())
            .output()
            .expect("this test needs `openssl` on the PATH");
        assert!(
            output.status.success(),
            "openssl {}: {}",
            args[0],
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// A Postgres address on the loopback that speaks TLS with one certificate and passes everything on.
struct Proxy {
    port: u16,
    /// Bytes a client sent inside TLS: the startup message, with the user name, is the first.
    received: Arc<AtomicUsize>,
}

impl Proxy {
    fn start(config: ServerConfig, upstream: String) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(AtomicUsize::new(0));
        let (config, count) = (Arc::new(config), Arc::clone(&received));
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let (config, upstream, count) = (Arc::clone(&config), upstream.clone(), Arc::clone(&count));
                // A client that refuses the certificate hangs up, which is an error here and what the test wants.
                std::thread::spawn(move || relay(client?, config, &upstream, &count));
            }
        });
        Self { port, received }
    }
}

fn relay(
    mut client: TcpStream,
    config: Arc<ServerConfig>,
    upstream: &str,
    received: &AtomicUsize,
) -> std::io::Result<()> {
    // `SSLRequest`: its length, then the code 80877103. `S` accepts it.
    let mut request = [0; 8];
    client.read_exact(&mut request)?;
    assert_eq!(request, [0, 0, 0, 8, 4, 210, 22, 47], "the client asks for TLS first");
    client.write_all(b"S")?;
    let mut client = StreamOwned::new(ServerConnection::new(config).map_err(std::io::Error::other)?, client);
    while client.conn.is_handshaking() {
        client.conn.complete_io(&mut client.sock)?;
    }
    let mut server = TcpStream::connect(upstream)?;
    // One thread serves both directions, so neither read may wait for long.
    client.sock.set_read_timeout(Some(Duration::from_millis(1)))?;
    server.set_read_timeout(Some(Duration::from_millis(1)))?;
    loop {
        let sent = pass(&mut client, &mut server)?;
        received.fetch_add(sent.unwrap_or(0), Ordering::SeqCst);
        if sent == Some(0) || pass(&mut server, &mut client)? == Some(0) {
            return Ok(());
        }
    }
}

/// Copies what `from` has ready: `None` when that is nothing yet, `Some(0)` at its end.
fn pass(from: &mut impl Read, to: &mut impl Write) -> std::io::Result<Option<usize>> {
    let mut buffer = [0; 16 * 1024];
    match from.read(&mut buffer) {
        Ok(count) => {
            to.write_all(&buffer[..count])?;
            to.flush()?;
            Ok(Some(count))
        }
        Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The user info of `DATABASE_URL`, its `host:port`, and its database.
fn database_url() -> (String, String, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL must name the Postgres server for these tests");
    let rest = url.split_once("://").expect("DATABASE_URL is a postgres:// URL").1;
    let (authority, path) = rest.split_once('/').expect("DATABASE_URL names a database");
    let (user, address) = authority.rsplit_once('@').expect("DATABASE_URL names a user");
    let address = if address.contains(':') {
        address.to_owned()
    } else {
        format!("{address}:5432")
    };
    (user.to_owned(), address, path.split('?').next().unwrap_or_default().to_owned())
}

/// Runs a query through `proxy` with `mode` and, when given, the root certificate `root`.
fn query(project: &Project, proxy: &Proxy, mode: &str, root: Option<&Path>) -> Run {
    let (user, _, database) = database_url();
    let root = root.map_or(String::new(), |root| format!("&sslrootcert={}", root.display()));
    let url = format!("postgres://{user}@localhost:{}/{database}?sslmode={mode}{root}", proxy.port);
    project.kiseri(&["--database-url", &url, "sql", "select 'Alohomora' as spell"])
}

fn assert_connects(run: Run) {
    let run = run.ok();
    assert!(run.stdout.contains("Alohomora"), "{}", run.stdout);
}

/// The certificate is refused for `reason`, and the client sent nothing over the connection.
fn assert_refused(run: Run, proxy: &Proxy, reason: &str) {
    let run = run.failed();
    assert!(run.stderr.contains(reason), "expected {reason}: {}", run.stderr);
    assert_eq!(
        proxy.received.load(Ordering::SeqCst),
        0,
        "the client sent data before it refused"
    );
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn a_certificate_of_the_named_authority_connects_in_both_verifying_modes() {
    let project = Project::with_url("tls_trusted", "");
    let hogwarts = Authority::new(&project, "hogwarts");
    let config = hogwarts.server("castle", "DNS:localhost", VALID);
    let proxy = Proxy::start(config, database_url().1);
    for mode in ["verify-ca", "verify-full"] {
        assert_connects(query(&project, &proxy, mode, Some(&hogwarts.root())));
    }
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn only_verify_full_refuses_a_certificate_for_another_host() {
    let project = Project::with_url("tls_name", "");
    let hogwarts = Authority::new(&project, "hogwarts");
    let server = |file| hogwarts.server(file, "DNS:hogsmeade.example", VALID);
    let address = database_url().1;

    let proxy = Proxy::start(server("full"), address.clone());
    let run = query(&project, &proxy, "verify-full", Some(&hogwarts.root()));
    assert_refused(run, &proxy, "not valid for name");

    let proxy = Proxy::start(server("ca"), address);
    assert_connects(query(&project, &proxy, "verify-ca", Some(&hogwarts.root())));
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn an_unknown_authority_is_refused_by_the_verifying_modes_only() {
    let project = Project::with_url("tls_unknown", "");
    let hogwarts = Authority::new(&project, "hogwarts");
    let durmstrang = Authority::new(&project, "durmstrang");
    let proxy = Proxy::start(hogwarts.server("castle", "DNS:localhost", VALID), database_url().1);
    for mode in ["verify-ca", "verify-full"] {
        assert_refused(query(&project, &proxy, mode, None), &proxy, "UnknownIssuer");
        let run = query(&project, &proxy, mode, Some(&durmstrang.root()));
        assert_refused(run, &proxy, "UnknownIssuer");
    }
    // `require` encrypts and checks nothing, as in libpq.
    assert_connects(query(&project, &proxy, "require", None));
}

#[test]
#[ignore = "needs DATABASE_URL (just test-pg)"]
fn an_expired_certificate_is_refused_in_both_verifying_modes() {
    let project = Project::with_url("tls_expired", "");
    let hogwarts = Authority::new(&project, "hogwarts");
    // The wrong name too: `verify-ca` lets a name mismatch through and must not let the date through with it.
    let config = hogwarts.server("castle", "DNS:hogsmeade.example", EXPIRED);
    let proxy = Proxy::start(config, database_url().1);
    for mode in ["verify-ca", "verify-full"] {
        let run = query(&project, &proxy, mode, Some(&hogwarts.root()));
        assert_refused(run, &proxy, "xpired");
    }
}
