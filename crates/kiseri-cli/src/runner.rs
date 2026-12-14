//! Rust migrations: the `kiseri` binary cannot load code at run time, so a folder holding `.rs`
//! files hands the command to the user's own binary, the `[migrations] runner`.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use crate::cli::{Command as Cmd, DatabaseCommand, MigrationCommand};
use crate::context::Context;
use crate::error::CliError;
use crate::url::mask_url;

/// Set in the environment of the runner, so a runner that starts `kiseri` again (a mistaken
/// `runner = "kiseri"`) fails instead of starting processes without end.
const ACTIVE: &str = "KISERI_RUNNER_ACTIVE";

/// Whether `command` has to go to the runner: it works on the database through the migrations
/// (`create` and `fix` only touch files, so they never delegate), and the folder holds a `.rs`
/// file. A folder that cannot be read is left to the command, which reports it.
pub(crate) fn needed(command: &Cmd, migrations_dir: &Path) -> bool {
    let runs_migrations = matches!(
        command,
        Cmd::Migration(
            MigrationCommand::Run { .. }
                | MigrationCommand::Rollback { .. }
                | MigrationCommand::Reset { .. }
                | MigrationCommand::Fresh { .. }
                | MigrationCommand::Status
        ) | Cmd::Database(DatabaseCommand::Reset { .. })
    );
    runs_migrations && holds_rust_file(migrations_dir)
}

fn holds_rust_file(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.path().is_file() && entry.file_name().to_string_lossy().ends_with(".rs"))
    })
}

/// Runs the configured runner with the command line `args` of this process and returns its exit
/// code. The runner starts in the config directory, so its own relative paths and its `kiseri.toml`
/// lookup match this run's.
pub(crate) fn delegate(context: &Context, args: &[OsString]) -> Result<u8, CliError> {
    let Some(words) = context.runner() else {
        return Err(CliError::Runner(format!(
            "{} holds Rust migrations, which the `kiseri` binary cannot run; set `runner` under `[migrations]` in kiseri.toml to the command that runs your binary, such as `runner = \"cargo run --bin migrate --\"`",
            context.migrations_dir().display()
        )));
    };
    if std::env::var_os(ACTIVE).is_some() {
        return Err(CliError::Runner(
            "the runner started Kiseri again; `runner` must run a binary that calls `kiseri_cli::run`".to_owned(),
        ));
    }
    let Some((program, leading)) = words.split_first() else {
        return Err(CliError::Runner("`runner` under `[migrations]` is empty".to_owned()));
    };
    let forwarded = forwarded(args, context.config_file());
    let shown: Vec<String> = words
        .iter()
        .cloned()
        .chain(forwarded.iter().map(|arg| arg.to_string_lossy().into_owned()))
        .map(|word| shown_word(&word))
        .collect();
    let _ = writeln!(io::stderr(), "running {}", shown.join(" "));
    let status = Command::new(program)
        .args(leading)
        .args(forwarded)
        .current_dir(context.config_dir())
        .env(ACTIVE, "1")
        .status()
        .map_err(|error| CliError::io(format!("cannot start the runner `{program}`"), error))?;
    match status.code() {
        Some(code) => Ok(u8::try_from(code).unwrap_or(1)),
        None => Err(CliError::Runner(format!("the runner `{program}` was stopped by a signal"))),
    }
}

/// A word of the command line as it prints: the password of a database URL inside it hidden, and
/// quotes around a word that a shell would split.
fn shown_word(word: &str) -> String {
    let word = match word.find("://") {
        Some(at) => {
            let start = word[..at]
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
                .map_or(0, |found| found + 1);
            format!("{}{}", &word[..start], mask_url(&word[start..]))
        }
        None => word.to_owned(),
    };
    if word.is_empty() || word.contains(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | '\\')) {
        format!("'{}'", word.replace('\'', "'\\''"))
    } else {
        word
    }
}

/// The arguments the runner gets: the config file this run found, as an absolute path, and the
/// command line without `-c` and `-C`. The runner starts in the config directory, where a
/// relative `-C` or `-c` would point somewhere else.
fn forwarded(args: &[OsString], config_file: Option<&Path>) -> Vec<OsString> {
    let mut out: Vec<OsString> = config_file
        .map(|file| vec![OsString::from("-c"), file.as_os_str().to_owned()])
        .unwrap_or_default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        match text.as_ref() {
            "-c" | "-C" | "--config" => {
                args.next();
            }
            _ if text.starts_with("--config=") || text.starts_with("-C") || text.starts_with("-c") => {}
            _ => out.push(arg.clone()),
        }
    }
    out
}

/// Splits `text` into words the way a shell does, without running one: whitespace separates,
/// single quotes keep everything literal, double quotes keep it too except `\"` and `\\`, and a
/// backslash outside quotes takes the next character literally. No variable, glob, or `~`
/// expansion: `${VAR}` is expanded in each word afterwards, so a value with spaces stays one word.
pub(crate) fn split(text: &str) -> Result<Vec<String>, CliError> {
    let unclosed = |quote: char| CliError::Runner(format!("`runner` has an unclosed {quote} quote"));
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            '\'' => {
                started = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => return Err(unclosed('\'')),
                    }
                }
            }
            '"' => {
                started = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c @ ('"' | '\\')) => word.push(c),
                            Some(c) => {
                                word.push('\\');
                                word.push(c);
                            }
                            None => return Err(unclosed('"')),
                        },
                        Some(c) => word.push(c),
                        None => return Err(unclosed('"')),
                    }
                }
            }
            '\\' => {
                started = true;
                match chars.next() {
                    Some(c) => word.push(c),
                    None => word.push('\\'),
                }
            }
            c => {
                started = true;
                word.push(c);
            }
        }
    }
    if started {
        words.push(word);
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        split(text).unwrap()
    }

    fn strings(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn split_follows_shell_quoting_without_a_shell() {
        assert_eq!(words("cargo run --bin migrate --"), ["cargo", "run", "--bin", "migrate", "--"]);
        assert_eq!(words("  cargo\trun  "), ["cargo", "run"]);
        assert_eq!(
            words(r#"./bin/migrate "Platform 9 3/4" 'wand $HOME'"#),
            ["./bin/migrate", "Platform 9 3/4", "wand $HOME"]
        );
        assert_eq!(words(r#"run "say \"Lumos\"" a\ b"#), ["run", r#"say "Lumos""#, "a b"]);
        assert_eq!(words(r#"run "C:\wands" 'it''s'"#), ["run", r"C:\wands", "its"]);
        assert_eq!(words("run '' x"), ["run", "", "x"]);
        assert_eq!(words("a'b c'd"), ["ab cd"]);
        assert!(words("").is_empty() && words("   ").is_empty());
    }

    #[test]
    fn the_printed_command_hides_a_database_url_password() {
        assert_eq!(shown_word("migration:run"), "migration:run");
        assert_eq!(shown_word("Platform 9 3/4"), "'Platform 9 3/4'");
        assert_eq!(
            shown_word("--database-url=postgres://harry:SECRETPW@db.example.com/hogwarts"),
            "--database-url=postgres://harry:***@db.example.com/hogwarts"
        );
        assert_eq!(
            shown_word("postgres://harry:pa/SECRETPW@db.example.com/hogwarts"),
            "postgres://harry:***@db.example.com/hogwarts"
        );
        assert_eq!(shown_word("ftp://x"), "ftp://x");
    }

    #[test]
    fn an_unclosed_quote_is_an_error() {
        for text in ["run 'wand", "run \"wand", "run \"wand\\"] {
            let error = split(text).unwrap_err().to_string();
            assert!(error.contains("unclosed"), "{text}: {error}");
        }
    }

    #[test]
    fn the_runner_gets_the_command_line_without_the_path_flags() {
        let args = strings(&[
            "-C",
            "hogwarts",
            "migration:run",
            "--allow-unordered",
            "-c",
            "other.toml",
            "--database-url",
            "sqlite:x.db",
        ]);
        assert_eq!(
            forwarded(&args, Some(Path::new("/srv/hogwarts/kiseri.toml"))),
            strings(&[
                "-c",
                "/srv/hogwarts/kiseri.toml",
                "migration:run",
                "--allow-unordered",
                "--database-url",
                "sqlite:x.db"
            ])
        );
        let attached = strings(&[
            "--config=a.toml",
            "-Chogwarts",
            "-cb.toml",
            "--config",
            "c.toml",
            "migration:status",
        ]);
        assert_eq!(forwarded(&attached, None), strings(&["migration:status"]));
    }

    #[test]
    fn only_the_commands_that_run_migrations_go_to_the_runner() {
        let dir = std::env::temp_dir().join(format!("kiseri-cli-runner-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("000001_create_wizard_table.sql"), "-- +kiseri-up\n").unwrap();
        let status = Cmd::Migration(MigrationCommand::Status);
        assert!(!needed(&status, &dir));
        fs::write(dir.join("000002_add_owl.rs"), "").unwrap();
        assert!(needed(&status, &dir));
        assert!(needed(
            &Cmd::Migration(MigrationCommand::Reset {
                force: true,
                ignore_checksum: false
            }),
            &dir
        ));
        assert!(!needed(&Cmd::Migration(MigrationCommand::Fix), &dir));
        assert!(!needed(
            &Cmd::Migration(MigrationCommand::Create {
                name: "add_owl".to_owned(),
                timestamp: false,
                rust: true
            }),
            &dir
        ));
        assert!(!needed(&Cmd::Init, &dir));
        assert!(!needed(&status, &dir.join("missing")));
        fs::remove_dir_all(dir).unwrap();
    }
}
