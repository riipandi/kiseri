//! The `schema:` commands: `schema:generate` writes a `#[derive(Table)]` struct for every table and
//! view the database reports.

mod names;
mod render;
mod types;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use kiseri::introspection::DatabaseMetadataOptions;

use crate::cli::SchemaCommand;
use crate::context::Context;
use crate::error::CliError;

pub(crate) async fn execute(command: &SchemaCommand, context: &Context) -> Result<(), CliError> {
    match command {
        SchemaCommand::Generate { output, stdout } => generate(context, output.as_deref(), *stdout).await,
    }
}

async fn generate(context: &Context, output: Option<&Path>, stdout: bool) -> Result<(), CliError> {
    let session = context.session().await?;
    let tables = session
        .db
        .introspection()
        .get_tables_with(DatabaseMetadataOptions {
            migration_table: Some(context.migration_table().to_owned()),
            ..Default::default()
        })
        .await?;
    let text = render::render(&tables, session.engine);
    if stdout {
        print!("{text}");
        return Ok(());
    }
    // `--output` is what the user typed, so it is relative to where they are; the config key is
    // relative to the config file, like every other path in it.
    let path = match output {
        Some(path) => context.working_dir().join(path),
        None => context.schema_output().to_path_buf(),
    };
    write(&path, &text)?;
    println!("wrote {} ({} tables)", path.display(), tables.len());
    Ok(())
}

/// Writes `text` to `path`, making the folders above it. An existing file is replaced only when it
/// starts with the generated-file marker, so a mistyped path never destroys a source file. The
/// marker is read from the handle that is then rewritten, so the file cannot be swapped between the
/// check and the write.
fn write(path: &Path, text: &str) -> Result<(), CliError> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|error| CliError::io(format!("cannot create {}", parent.display()), error))?;
    }
    let failed = |error| CliError::io(format!("cannot write {}", path.display()), error);
    // `create_new` makes the fresh case atomic: a file that appears meanwhile is not overwritten.
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(mut file) => file.write_all(text.as_bytes()).map_err(failed),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let mut file = OpenOptions::new().read(true).write(true).open(path).map_err(failed)?;
            if !starts_with_marker(&mut file).map_err(failed)? {
                return Err(CliError::Exists(path.to_path_buf()));
            }
            file.seek(SeekFrom::Start(0)).map_err(failed)?;
            file.set_len(0).map_err(failed)?;
            file.write_all(text.as_bytes()).map_err(failed)
        }
        Err(error) => Err(failed(error)),
    }
}

/// Whether `file` starts with the marker. Only the marker's length is read.
fn starts_with_marker(file: &mut File) -> io::Result<bool> {
    let mut start = Vec::new();
    file.take(render::MARKER.len() as u64).read_to_end(&mut start)?;
    Ok(start == render::MARKER.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kiseri-cli-schema-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_new_file_is_written_with_its_folders() {
        let dir = scratch("new");
        let path = dir.join("src/generated/schema.rs");
        write(&path, "text").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "text");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_generated_file_is_replaced() {
        let dir = scratch("again");
        let path = dir.join("schema.rs");
        let first = format!("{}\nold\n", render::MARKER);
        fs::write(&path, &first).unwrap();
        write(&path, "new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn another_file_is_refused_and_left_alone() {
        let dir = scratch("refuse");
        for (name, content) in [
            ("main.rs", &b"fn main() {}\n"[..]),
            ("short.rs", b"//"),
            ("binary.rs", &[0xff, 0xfe]),
        ] {
            let path = dir.join(name);
            fs::write(&path, content).unwrap();
            let error = write(&path, "new").unwrap_err();
            assert!(matches!(error, CliError::Exists(ref found) if *found == path), "{name}");
            assert_eq!(fs::read(&path).unwrap(), content, "{name}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_in_the_way_is_an_error() {
        let dir = scratch("folder");
        assert!(matches!(write(&dir, "new"), Err(CliError::Io { .. })));
        fs::remove_dir_all(dir).unwrap();
    }
}
