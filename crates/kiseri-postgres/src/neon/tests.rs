use super::*;

#[test]
fn only_a_pooled_host_under_neon_tech_is_a_pooler() {
    for (host, neon, pooler) in [
        ("ep-cool-owl-123456-pooler.eu-central-1.aws.neon.tech", true, true),
        ("ep-cool-owl-123456-pooler.c-2.eu-central-1.aws.neon.tech", true, true),
        ("EP-COOL-OWL-123456-POOLER.eu-central-1.aws.NEON.tech.", true, true),
        ("ep-cool-owl-123456.eu-central-1.aws.neon.tech", true, false),
        ("ep-cool-owl.eu-pooler.aws.neon.tech", true, false),
        ("ep-cool-owl-pooler.neon.tech.example.com", false, false),
        ("ep-cool-owl-pooler.notneon.tech", false, false),
        ("hogwarts-pooler.example.com", false, false),
        ("neon.tech", false, false),
        ("localhost", false, false),
    ] {
        assert_eq!((is_neon(host), is_neon_pooler(host)), (neon, pooler), "{host}");
    }
}

#[test]
fn one_pooled_host_in_the_connection_string_is_enough() {
    let config = |url: &str| url.parse::<Config>().unwrap();
    let mixed = config("host=db.example.com,ep-owl-pooler.aws.neon.tech user=harry");
    assert!(names_neon(&mixed) && names_a_pooler(&mixed));
    let direct = config("postgres://harry@ep-owl.aws.neon.tech/hogwarts");
    assert!(names_neon(&direct) && !names_a_pooler(&direct));
}

#[cfg(feature = "runtime-tokio")]
mod connections {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    use kiseri::driver::Driver;

    use crate::{PostgresDriver, TokioRuntime};

    /// The code of the packet that asks a server for TLS.
    const SSL_REQUEST: [u8; 8] = [0, 0, 0, 8, 4, 210, 22, 47];

    /// What a server at 127.0.0.1 receives from a driver told that it is `host`: the first eight
    /// bytes, and what follows once the server has answered them with `answer`.
    async fn received(host: &str, sslmode: &str, answer: &'static [u8]) -> (Vec<u8>, Vec<u8>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut first = vec![0; 8];
            socket.read_exact(&mut first).unwrap();
            socket.write_all(answer).unwrap();
            let mut rest = vec![0; 4096];
            let read = socket.read(&mut rest).unwrap_or(0);
            rest.truncate(read);
            (first, rest)
        });
        let url = format!("host={host} hostaddr=127.0.0.1 port={port} user=harry password=horcrux sslmode={sslmode}");
        let driver = PostgresDriver::builder(&url)
            .runtime(TokioRuntime::new())
            .build()
            .unwrap();
        assert!(driver.acquire_connection().await.is_err());
        server.join().unwrap()
    }

    #[tokio::test]
    async fn a_neon_host_gets_tls_for_its_own_name() {
        for sslmode in ["require", "prefer", "disable"] {
            let host = "ep-owl-pooler.eu-central-1.aws.neon.tech";
            let (first, hello) = received(host, sslmode, b"S").await;
            assert_eq!(first, SSL_REQUEST, "{sslmode}");
            assert_eq!(hello.first(), Some(&0x16), "{sslmode}: not a TLS handshake");
            assert!(
                hello.windows(host.len()).any(|bytes| bytes == host.as_bytes()),
                "{sslmode}: the handshake does not name the host"
            );
        }
    }

    #[tokio::test]
    async fn a_neon_host_without_tls_is_sent_nothing_more() {
        let (first, rest) = received("ep-owl.eu-central-1.aws.neon.tech", "prefer", b"N").await;
        assert_eq!(first, SSL_REQUEST);
        assert!(rest.is_empty(), "{} bytes sent in the clear", rest.len());
    }

    #[tokio::test]
    async fn another_host_is_not_asked_for_tls() {
        let (first, _) = received("db.example.com", "prefer", b"E").await;
        assert_ne!(first, SSL_REQUEST);
    }
}
