//! `migration:create`: a new migration file with a template picked from its name.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use super::files;
use crate::config::Naming;
use crate::context::Context;
use crate::error::CliError;

/// Leaves room for the version, the extension, and the 255 bytes the migration table holds.
const MAX_NAME_LENGTH: usize = 200;

pub(crate) fn create(context: &Context, name: &str, timestamp: bool, rust: bool) -> Result<(), CliError> {
    validate_name(name, "migration", "create_wizard_table")?;
    let dir = context.migrations_dir();
    fs::create_dir_all(dir).map_err(|error| CliError::io(format!("cannot create {}", dir.display()), error))?;
    let existing = files::list(dir)?;
    let stamped = timestamp || context.naming() == Naming::Timestamp;
    // One ordering rule per folder: a timestamp file made on a branch must not sort around the sequence.
    if let Some(clash) = existing.iter().find(|file| file.is_timestamp() != stamped) {
        let message = if stamped {
            format!(
                "{} holds sequence-numbered migrations, such as {}, and a folder cannot mix them with timestamps; \
                 drop `--timestamp` and `naming = \"timestamp\"`",
                dir.display(),
                clash.file
            )
        } else {
            format!(
                "{} holds timestamp migrations, such as {}, and a folder cannot mix them with sequence numbers; \
                 run `kiseri migration:fix` to renumber them, or pass `--timestamp`",
                dir.display(),
                clash.file
            )
        };
        return Err(CliError::Invalid(message));
    }
    let version = if stamped {
        let version = utc_timestamp(SystemTime::now());
        if let Some(clash) = existing.iter().find(|file| file.version.to_string() == version) {
            return Err(CliError::Invalid(format!(
                "{} already has the version {version}; run the command again in a second",
                clash.file
            )));
        }
        version
    } else {
        format!("{:08}", files::next_sequence(&existing))
    };
    let path = dir.join(format!("{version}_{name}.{}", if rust { "rs" } else { "sql" }));
    write_new(&path, &template(name, rust))?;
    let _ = writeln!(io::stdout(), "created {}", path.display());
    Ok(())
}

/// Writes `text` to a file that must not exist yet, so a migration is never overwritten.
pub(crate) fn write_new(path: &Path, text: &str) -> Result<(), CliError> {
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Err(CliError::Exists(path.to_owned())),
        Err(error) => return Err(CliError::io(format!("cannot create {}", path.display()), error)),
    };
    file.write_all(text.as_bytes())
        .map_err(|error| CliError::io(format!("cannot write {}", path.display()), error))
}

/// A name for a file the user will read in a folder: snake case, short enough for the migration
/// table. `what` and `example` shape the message (`migration`, `create_wizard_table`).
pub(crate) fn validate_name(name: &str, what: &str, example: &str) -> Result<(), CliError> {
    let snake = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if !snake || name.len() > MAX_NAME_LENGTH {
        return Err(CliError::Invalid(format!(
            "`{name}` is not a {what} name: use snake case, such as `{example}` (a-z, 0-9, and _, at most {MAX_NAME_LENGTH} characters)"
        )));
    }
    Ok(())
}

/// What a name asks for: `create_<table>_table`, `add_<column>_to_<table>` or
/// `<column>_to_<table>`, or nothing in particular.
#[derive(Debug, PartialEq, Eq)]
enum Shape<'a> {
    Create { table: &'a str },
    Alter { column: &'a str, table: &'a str },
    Empty,
}

fn shape(name: &str) -> Shape<'_> {
    let create = name
        .strip_prefix("create_")
        .and_then(|rest| rest.strip_suffix("_table"))
        .filter(|table| !table.is_empty());
    if let Some(table) = create {
        return Shape::Create { table };
    }
    // The last `_to_` splits, so a column such as `back_to_school` keeps its own `_to_`.
    let alter = name
        .strip_prefix("add_")
        .unwrap_or(name)
        .rsplit_once("_to_")
        .filter(|(column, table)| !column.is_empty() && !table.is_empty());
    match alter {
        Some((column, table)) => Shape::Alter { column, table },
        None => Shape::Empty,
    }
}

fn template(name: &str, rust: bool) -> String {
    match (shape(name), rust) {
        (Shape::Create { table }, false) => format!(
            "-- +kiseri-up\ncreate table {table} (\n    id integer primary key\n);\n\n-- +kiseri-down\ndrop table {table};\n"
        ),
        (Shape::Alter { column, table }, false) => format!(
            "-- +kiseri-up\nalter table {table}\n    add column {column} integer;\n\n-- +kiseri-down\nalter table {table}\n    drop column {column};\n"
        ),
        (Shape::Empty, false) => "-- +kiseri-up\n\n-- +kiseri-down\n\n".to_owned(),
        (Shape::Create { table }, true) => rust_template(
            &format!(
                "db.schema()\n        .create_table(\"{table}\")\n        .add_column_with(\"id\", \"integer\", |column| column.primary_key())\n        .execute()\n        .await"
            ),
            &format!("db.schema().drop_table(\"{table}\").execute().await"),
        ),
        (Shape::Alter { column, table }, true) => rust_template(
            &format!(
                "db.schema()\n        .alter_table(\"{table}\")\n        .add_column(\"{column}\", \"integer\")\n        .execute()\n        .await"
            ),
            &format!(
                "db.schema()\n        .alter_table(\"{table}\")\n        .drop_column(\"{column}\")\n        .execute()\n        .await"
            ),
        ),
        (Shape::Empty, true) => rust_template("let _ = db;\n    Ok(())", "let _ = db;\n    Ok(())"),
    }
}

fn rust_template(up: &str, down: &str) -> String {
    format!(
        "use kiseri::{{QueryCreator, Result}};\n\npub async fn up(db: &QueryCreator) -> Result<()> {{\n    {up}\n}}\n\npub async fn down(db: &QueryCreator) -> Result<()> {{\n    {down}\n}}\n"
    )
}

/// `YYYYMMDDHHMMSS` in UTC.
fn utc_timestamp(now: SystemTime) -> String {
    let seconds = now.duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let (year, month, day) = civil_from_days(days);
    let rest = seconds % 86_400;
    format!(
        "{year:04}{month:02}{day:02}{:02}{:02}{:02}",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// The proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn validate(name: &str) -> Result<(), CliError> {
        validate_name(name, "migration", "create_wizard_table")
    }

    #[test]
    fn names_must_be_snake_case() {
        assert!(validate("create_wizard_table").is_ok());
        assert!(validate("add_owl_2").is_ok());
        for bad in ["", "Create", "add-owl", "add owl", "créer", "../escape", "a.b"] {
            assert!(validate(bad).is_err(), "{bad}");
        }
        assert!(validate(&"a".repeat(MAX_NAME_LENGTH + 1)).is_err());
    }

    #[test]
    fn the_name_picks_the_shape() {
        assert_eq!(shape("create_wizard_table"), Shape::Create { table: "wizard" });
        assert_eq!(shape("create_magic_wand_table"), Shape::Create { table: "magic_wand" });
        assert_eq!(
            shape("add_house_id_to_wizard"),
            Shape::Alter {
                column: "house_id",
                table: "wizard"
            }
        );
        assert_eq!(
            shape("house_id_to_wizard"),
            Shape::Alter {
                column: "house_id",
                table: "wizard"
            }
        );
        assert_eq!(
            shape("add_back_to_school_to_wizard"),
            Shape::Alter {
                column: "back_to_school",
                table: "wizard"
            }
        );
        for plain in [
            "create_table",
            "create__table",
            "add_owl",
            "add_to_wizard",
            "add_owl_to_",
            "seed_houses",
        ] {
            assert_eq!(shape(plain), Shape::Empty, "{plain}");
        }
    }

    #[test]
    fn sql_templates_carry_both_markers() {
        let created = template("create_wizard_table", false);
        assert!(created.starts_with("-- +kiseri-up\ncreate table wizard ("));
        assert!(created.ends_with("-- +kiseri-down\ndrop table wizard;\n"));
        let altered = template("add_house_id_to_wizard", false);
        assert!(altered.contains("alter table wizard\n    add column house_id integer;"));
        assert!(altered.contains("drop column house_id;"));
        assert_eq!(template("sort_houses", false), "-- +kiseri-up\n\n-- +kiseri-down\n\n");
    }

    #[test]
    fn a_template_parses_as_a_migration() {
        for name in ["create_wizard_table", "add_house_id_to_wizard", "sort_houses"] {
            let migration = kiseri::migration::Migration::sql(&format!("00000001_{name}.sql"), &template(name, false));
            // A file that does not parse comes back with version 0.
            assert_eq!(migration.version(), 1, "{name}");
        }
    }

    #[test]
    fn rust_templates_define_up_and_down() {
        for name in ["create_wizard_table", "add_house_id_to_wizard", "sort_houses"] {
            let text = template(name, true);
            assert!(text.contains("pub async fn up(db: &QueryCreator) -> Result<()> {"), "{name}");
            assert!(text.contains("pub async fn down(db: &QueryCreator) -> Result<()> {"), "{name}");
        }
    }

    #[test]
    fn an_existing_file_is_never_overwritten() {
        let path = std::env::temp_dir().join(format!("kiseri-cli-write-new-{}.sql", std::process::id()));
        let _ = fs::remove_file(&path);
        write_new(&path, "-- +kiseri-up\n").unwrap();
        let error = write_new(&path, "-- replaced\n").unwrap_err();
        assert!(matches!(error, CliError::Exists(ref exists) if *exists == path));
        assert_eq!(fs::read_to_string(&path).unwrap(), "-- +kiseri-up\n");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn timestamps_are_utc() {
        let at = |seconds| utc_timestamp(UNIX_EPOCH + Duration::from_secs(seconds));
        assert_eq!(at(0), "19700101000000");
        assert_eq!(at(951_782_400 + 86_399), "20000229235959");
        assert_eq!(at(1_781_395_200 + 3_661), "20260614010101");
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }
}
