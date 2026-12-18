//! Encrypted files and the MVCC mode, both opened through the builder.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use kiseri::driver::Driver;
use kiseri::{Error, Kiseri, sql};
use kiseri_turso::{SqliteDialect, TursoDriver};

use common::{block_on, raw};

/// A directory for one test's database file, removed when the test ends.
struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "kiseri-turso-enc-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("hogwarts.db")
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Every cipher Turso lists, with the hex length of its key.
const CIPHERS: [(&str, usize); 8] = [
    ("aegis128l", 32),
    ("aegis128x2", 32),
    ("aegis128x4", 32),
    ("aegis256", 64),
    ("aegis256x2", 64),
    ("aegis256x4", 64),
    ("aes128gcm", 32),
    ("aes256gcm", 64),
];

fn key(length: usize, digit: char) -> String {
    digit.to_string().repeat(length)
}

fn open_encrypted(path: &Path, cipher: &str, hex_key: &str) -> kiseri::Result<TursoDriver> {
    block_on(TursoDriver::builder(path).encryption(cipher, hex_key).build())
}

/// Whether any file of `directory` (the database and its write-ahead log) holds `needle`.
fn files_hold(directory: &Path, needle: &str) -> bool {
    std::fs::read_dir(directory).unwrap().any(|entry| {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        bytes.windows(needle.len()).any(|window| window == needle.as_bytes())
    })
}

fn names(db: &Kiseri) -> Vec<String> {
    block_on(db.select_from("wizard").select("name").order_by("id").execute())
        .unwrap()
        .iter()
        .map(|row| row.get::<String>("name").unwrap())
        .collect()
}

#[test]
fn every_cipher_round_trips_and_keeps_plaintext_out_of_the_files() {
    for (cipher, length) in CIPHERS {
        let directory = Directory::new();
        let hex_key = key(length, 'a');
        {
            let db = Kiseri::new(SqliteDialect::new(open_encrypted(&directory.file(), cipher, &hex_key).unwrap()));
            block_on(sql::raw("create table wizard (id integer primary key, name text)").execute(&db)).unwrap();
            block_on(
                db.insert_into("wizard")
                    .values([("id", 1.into()), ("name", "Hermione Granger".into())])
                    .execute(),
            )
            .unwrap();
            assert_eq!(names(&db), ["Hermione Granger"], "{cipher}");
        }
        let db = Kiseri::new(SqliteDialect::new(open_encrypted(&directory.file(), cipher, &hex_key).unwrap()));
        assert_eq!(names(&db), ["Hermione Granger"], "{cipher} after reopening");
        assert!(
            !files_hold(&directory.0, "Hermione Granger"),
            "{cipher} left the text in a file"
        );
    }
}

#[test]
fn a_wrong_key_fails_at_open_without_echoing_it() {
    let directory = Directory::new();
    let right = key(64, 'a');
    let driver = open_encrypted(&directory.file(), "aegis256", &right).unwrap();
    block_on(run_all(&driver, &["create table wizard (id integer primary key, name text)"])).unwrap();
    drop(driver);

    let wrong = key(64, 'b');
    let error = open_encrypted(&directory.file(), "aegis256", &wrong).unwrap_err();
    assert!(matches!(error, Error::Database(_)), "{error:?}");
    assert!(!format!("{error:?} {error}").contains(&wrong));
}

#[test]
fn a_file_without_its_key_or_with_another_cipher_fails_at_open() {
    let directory = Directory::new();
    let driver = open_encrypted(&directory.file(), "aegis256", &key(64, 'a')).unwrap();
    block_on(run_all(&driver, &["create table wizard (id integer primary key, name text)"])).unwrap();
    drop(driver);

    let plain = block_on(TursoDriver::open(directory.file())).unwrap_err();
    assert!(matches!(plain, Error::Database(_)), "{plain:?}");
    let other_cipher = open_encrypted(&directory.file(), "aes256gcm", &key(64, 'a')).unwrap_err();
    assert!(matches!(other_cipher, Error::Database(_)), "{other_cipher:?}");
}

#[test]
fn a_bad_cipher_or_key_fails_at_open_without_echoing_the_key() {
    let directory = Directory::new();
    let cases = [
        ("chacha20", key(64, 'a')),
        ("aegis256", key(32, 'a')),
        ("aegis256", key(64, 'z')),
        ("aegis256", key(63, 'a')),
        ("aegis256", String::new()),
    ];
    for (cipher, hex_key) in cases {
        let error = open_encrypted(&directory.file(), cipher, &hex_key).unwrap_err();
        assert!(
            matches!(error, Error::Database(_) | Error::Driver(_)),
            "{cipher} {hex_key}: {error:?}"
        );
        let text = format!("{error:?} {error}");
        assert!(
            hex_key.is_empty() || !text.contains(&hex_key),
            "the error repeats the key: {text}"
        );
    }
}

#[test]
fn a_key_that_is_not_hex_fails_with_a_fixed_message_that_holds_none_of_it() {
    let directory = Directory::new();
    // A letter that appears nowhere in the fixed messages, at a position the engine would name.
    let mut hex_key = key(64, 'a');
    hex_key.replace_range(17..18, "Q");
    let wrong_length = format!("{}ab", key(64, 'c'));
    let cases = [
        ("aegis256", hex_key.clone()),
        ("aegis256", "Q".to_owned()),
        ("aegis128l", key(33, 'f')),
        ("aegis128l", key(64, 'f')),
        ("AES-256-GCM", key(32, 'f')),
        ("aegis256", wrong_length),
    ];
    for (cipher, key) in cases {
        let error = open_encrypted(&directory.file(), cipher, &key).unwrap_err();
        let text = format!("{error:?} {error}");
        assert!(matches!(error, Error::Driver(_)), "{cipher}: {text}");
        assert!(text.contains("encryption key"), "{text}");
        assert!(!text.contains('Q'), "the error repeats a character of the key: {text}");
        assert!(!text.contains("position") && !text.contains("Invalid hex"), "{text}");
    }
    let text = open_encrypted(&directory.file(), "aegis256", &hex_key)
        .unwrap_err()
        .to_string();
    assert!(text.contains("must be hex digits"), "{text}");
    // A trailing newline from a key file is fine.
    open_encrypted(&directory.file(), "aegis256", &format!("{}\n", key(64, 'a'))).unwrap();
}

#[test]
fn the_builders_debug_output_leaves_the_key_out() {
    let hex_key = key(64, 'c');
    let builder = TursoDriver::builder("hogwarts.db")
        .encryption("aegis256", hex_key.as_str())
        .mvcc(true);
    let text = format!("{builder:?}");
    assert!(text.contains("aegis256") && text.contains("mvcc"), "{text}");
    assert!(!text.contains(&hex_key), "{text}");
}

/// Runs raw statements on one connection of `driver`, in order.
async fn run_all(driver: &TursoDriver, statements: &[&'static str]) -> kiseri::Result<()> {
    let mut connection = driver.acquire_connection().await?;
    for statement in statements {
        connection.execute_query(&raw(statement)).await?;
    }
    driver.release_connection(connection).await
}

#[test]
fn begin_concurrent_needs_the_mvcc_option_and_the_file_remembers_it() {
    let directory = Directory::new();
    let plain = block_on(TursoDriver::open(directory.file())).unwrap();
    block_on(run_all(&plain, &["create table wizard (id integer primary key, name text)"])).unwrap();
    let refused = block_on(run_all(&plain, &["begin concurrent"])).unwrap_err();
    assert!(refused.to_string().contains("MVCC"), "{refused}");
    drop(plain);

    let mvcc = block_on(TursoDriver::builder(directory.file()).mvcc(true).build()).unwrap();
    block_on(run_all(
        &mvcc,
        &[
            "begin concurrent",
            "insert into wizard (id, name) values (1, 'Luna Lovegood')",
            "commit",
        ],
    ))
    .unwrap();
    drop(mvcc);

    // Without the option the file is still MVCC.
    let again = block_on(TursoDriver::open(directory.file())).unwrap();
    let db = Kiseri::new(SqliteDialect::new(again.clone()));
    assert_eq!(names(&db), ["Luna Lovegood"]);
    block_on(run_all(&again, &["begin concurrent", "rollback"])).unwrap();
}

#[test]
fn two_connections_write_at_once_under_mvcc_and_a_clash_loses() {
    let directory = Directory::new();
    {
        let driver = block_on(TursoDriver::builder(directory.file()).mvcc(true).build()).unwrap();
        block_on(run_all(
            &driver,
            &[
                "create table wizard (id integer primary key, name text)",
                "insert into wizard (id, name) values (1, 'Cedric Diggory'), (2, 'Cho Chang')",
            ],
        ))
        .unwrap();
    }
    // The driver holds one connection, so two writers come from the engine itself, on the file the
    // option switched to MVCC.
    block_on(async {
        let database = turso::Builder::new_local(directory.file().to_str().unwrap())
            .build()
            .await
            .unwrap();
        let first = database.connect().unwrap();
        let second = database.connect().unwrap();
        first.execute("begin concurrent", ()).await.unwrap();
        second.execute("begin concurrent", ()).await.unwrap();
        first
            .execute("update wizard set name = 'Cedric' where id = 1", ())
            .await
            .unwrap();
        second
            .execute("update wizard set name = 'Cho' where id = 2", ())
            .await
            .unwrap();
        first.execute("commit", ()).await.unwrap();
        second.execute("commit", ()).await.unwrap();

        first.execute("begin concurrent", ()).await.unwrap();
        second.execute("begin concurrent", ()).await.unwrap();
        first
            .execute("update wizard set name = 'Harry' where id = 1", ())
            .await
            .unwrap();
        let clash = second
            .execute("update wizard set name = 'Ron' where id = 1", ())
            .await
            .unwrap_err();
        assert!(clash.to_string().contains("Write-write conflict"), "{clash}");
        first.execute("commit", ()).await.unwrap();
    });
}
