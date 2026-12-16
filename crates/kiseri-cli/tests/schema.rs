//! `kiseri schema:generate` against SQLite files: the text of the generated file (compared with a
//! committed copy that is compiled and used below), where it is written, and what it refuses to
//! overwrite. `KISERI_BLESS=1 cargo test -p kiseri-cli --test schema` rewrites the committed copy.

#![cfg(feature = "sqlite")]

mod common;

use common::Project;
use kiseri::Kiseri;
use kiseri::table::Table;
use kiseri_sqlite::{SqliteDialect, SqliteDriver};

/// The generated file of `SETUP`, compiled into this test.
#[allow(dead_code, unreachable_pub)]
#[path = "golden/sqlite_schema.rs"]
mod sqlite_schema;

const SETUP: &[&str] = &[
    "create table house (id integer primary key autoincrement, name text not null, founder text)",
    "create table wizard (id integer primary key, first_name text not null, last_name text not null, \
     house_id integer references house (id), wand_length real, owl blob, is_prefect boolean not null default 0, \
     notes json)",
    "create view prefect as select id, first_name from wizard where is_prefect",
    "create table \"great hall\" (\"table\" text not null, \"Seat Number\" integer, \"type\" text, \"self\" text)",
];

fn fixture(name: &str) -> Project {
    let project = Project::sqlite(name);
    for statement in SETUP {
        project.kiseri(&["sql", statement]).ok();
    }
    project
}

#[test]
fn the_generated_file_matches_the_committed_copy() {
    let generated = fixture("schema_golden")
        .kiseri(&["schema:generate", "--stdout"])
        .ok()
        .stdout;
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/sqlite_schema.rs");
    if std::env::var_os("KISERI_BLESS").is_some() {
        std::fs::write(path, &generated).unwrap();
    }
    assert_eq!(
        generated,
        std::fs::read_to_string(path).unwrap(),
        "run `KISERI_BLESS=1 cargo test -p kiseri-cli --test schema` to rewrite {path}"
    );
}

#[test]
fn the_generated_structs_read_insert_and_update() {
    use sqlite_schema::{GreatHall, House, NewHouse, NewWizard, Wizard, WizardPatch};

    let project = fixture("schema_use");
    let db = Kiseri::new(SqliteDialect::new(SqliteDriver::open(project.dir.join("hogwarts.db")).unwrap()));
    let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        db.insert_into(House::TABLE)
            .values(NewHouse {
                name: "Gryffindor".into(),
                founder: Some("Godric Gryffindor".into()),
            })
            .execute()
            .await
            .unwrap();
        // A `None` default leaves the column out of a one-row insert; SQLite cannot write `default` in a
        // row of several, so these go one at a time.
        db.insert_into(Wizard::TABLE)
            .values(NewWizard {
                first_name: "Hermione".into(),
                last_name: "Granger".into(),
                house_id: Some(1),
                wand_length: Some(10.75),
                owl: None,
                is_prefect: None,
                notes: None,
            })
            .execute()
            .await
            .unwrap();
        db.insert_into(Wizard::TABLE)
            .values(NewWizard {
                first_name: "Harry".into(),
                last_name: "Potter".into(),
                house_id: None,
                wand_length: None,
                owl: Some(b"Hedwig".to_vec()),
                is_prefect: Some(false),
                notes: None,
            })
            .execute()
            .await
            .unwrap();

        // The CLI's SQLite build binds no JSON, so the document goes in as text and reads as JSON.
        project
            .kiseri(&[
                "sql",
                r#"update wizard set notes = '{"pet": "Crookshanks"}' where last_name = 'Granger'"#,
            ])
            .ok();

        db.update_table(Wizard::TABLE)
            .set_from(WizardPatch {
                is_prefect: Some(true),
                ..Default::default()
            })
            .and_where(Wizard::LAST_NAME, "=", "Granger")
            .execute()
            .await
            .unwrap();

        let prefects = db
            .select_from(Wizard::TABLE)
            .select_all()
            .and_where(Wizard::IS_PREFECT, "=", true)
            .execute_as::<Wizard>()
            .await
            .unwrap();
        assert_eq!(prefects.len(), 1);
        assert_eq!(prefects[0].first_name, "Hermione");
        assert_eq!(prefects[0].wand_length, Some(10.75));
        assert_eq!(prefects[0].notes, Some(serde_json::json!({ "pet": "Crookshanks" })));
        assert_eq!(prefects[0].id, 1);

        let houses = db
            .select_from(Wizard::TABLE)
            .inner_join(House::TABLE, Wizard::HOUSE_ID, House::ID)
            .select((Wizard::FIRST_NAME, House::NAME))
            .execute()
            .await
            .unwrap();
        assert_eq!(houses.len(), 1);
        assert_eq!(houses[0].get::<String>("name").unwrap(), "Gryffindor");

        let potter = db
            .select_from(Wizard::TABLE)
            .select_all()
            .and_where(Wizard::HOUSE_ID, "is", None::<i64>)
            .execute_take_first_or_throw_as::<Wizard>()
            .await
            .unwrap();
        assert_eq!(potter.owl.as_deref(), Some(&b"Hedwig"[..]));
        assert!(!potter.is_prefect);

        // The table whose names are not Rust identifiers reads through the renamed fields.
        assert_eq!(GreatHall::column_names(), ["table", "Seat Number", "type", "self"]);
    });
}

#[test]
fn it_writes_the_configured_file_and_rewrites_it_on_a_rerun() {
    let project = fixture("schema_write");
    let first = project.kiseri(&["schema:generate"]).ok();
    assert!(
        first.stdout.starts_with("wrote ") && first.stdout.contains("(4 tables)"),
        "{}",
        first.stdout
    );
    let text = project.read("src/schema.rs");
    assert!(text.starts_with("// Generated by `kiseri schema:generate`."));
    assert!(text.contains("pub struct Wizard {"));

    // Same database, same bytes.
    project.kiseri(&["schema:generate"]).ok();
    assert_eq!(project.read("src/schema.rs"), text);

    // A new table shows in the next run, and the file is replaced.
    project
        .kiseri(&["sql", "create table spell (id integer primary key, name text not null)"])
        .ok();
    project.kiseri(&["schema:generate"]).ok();
    assert!(project.read("src/schema.rs").contains("pub struct Spell {"));
}

#[test]
fn the_output_comes_from_the_flag_or_the_config_key() {
    let project = fixture("schema_output");
    project.write(
        "kiseri.toml",
        "database_url = \"sqlite:hogwarts.db\"\n[schema]\noutput = \"gen/hogwarts.rs\"\n",
    );
    project.kiseri(&["schema:generate"]).ok();
    assert!(project.exists("gen/hogwarts.rs") && !project.exists("src/schema.rs"));

    // The flag wins, and is relative to the working directory.
    project.kiseri(&["schema:generate", "--output", "other/spells.rs"]).ok();
    assert!(project.exists("other/spells.rs"));
}

#[test]
fn stdout_writes_no_file() {
    let project = fixture("schema_stdout");
    let run = project.kiseri(&["schema:generate", "--stdout"]).ok();
    assert!(run.stdout.contains("pub struct House {"), "{}", run.stdout);
    assert!(!project.exists("src"));
    project
        .kiseri(&["schema:generate", "--stdout", "--output", "x.rs"])
        .usage_error();
}

#[test]
fn a_file_it_did_not_write_is_left_alone() {
    let project = fixture("schema_refuse");
    project.write("src/schema.rs", "fn hermione() {}\n");
    let run = project.kiseri(&["schema:generate"]).failed();
    assert!(
        run.stderr.contains("already exists; refusing to overwrite it"),
        "{}",
        run.stderr
    );
    assert_eq!(project.read("src/schema.rs"), "fn hermione() {}\n");
}

#[test]
fn the_migration_table_is_not_a_struct() {
    let project = Project::sqlite("schema_migration_table");
    project.write("migrations/00000001_create_owl_table.sql", "-- +kiseri-up\ncreate table owl (id integer primary key, name text not null);\n\n-- +kiseri-down\ndrop table owl;\n");
    project.kiseri(&["migration:run"]).ok();
    let run = project.kiseri(&["schema:generate", "--stdout"]).ok();
    assert!(run.stdout.contains("pub struct Owl {"), "{}", run.stdout);
    assert!(!run.stdout.contains("KiseriMigration"), "{}", run.stdout);
}

#[test]
fn it_honors_the_dir_and_env_file_flags() {
    let project = Project::with_url("schema_flags", "${HOGWARTS_DB}");
    let database = project.dir.join("hogwarts.db");
    project.write("alt.env", &format!("HOGWARTS_DB=sqlite:{}\n", database.display()));
    project
        .kiseri(&[
            "--env-file",
            "alt.env",
            "sql",
            "create table house (id integer primary key, name text)",
        ])
        .ok();
    // From another directory: -D finds the config, --env-file (relative to -D) supplies the URL.
    let run = common::run(
        &std::env::temp_dir(),
        &[
            "-D",
            project.dir.to_str().unwrap(),
            "--env-file",
            "alt.env",
            "schema:generate",
            "--stdout",
        ],
    )
    .ok();
    assert!(run.stdout.contains("pub struct House {"), "{}", run.stdout);
}
