//! The `migration:` commands. They run the core `Migrator` and print what it reports; the logic
//! is the core's.

pub(crate) mod create;
mod files;
mod fix;

use std::io::{self, Write};

use kiseri::Kiseri;
use kiseri::migration::{
    Migration, MigrationDirection, MigrationResult, MigrationState, MigrationStatus, Migrator, Seed, read_sql_dir,
};

use crate::cli::MigrationCommand;
use crate::context::{Context, open_postgres};
use crate::database;
use crate::error::CliError;
use crate::guard;
use crate::seed;
use crate::url::{PostgresAddress, Target};

/// Where the migrations and the seeds come from: the `.sql` files of their folders, or the lists a
/// user's binary embedded with `kiseri::migrations!` and `kiseri::seeds!`.
pub(crate) enum Source {
    Folder,
    Embedded {
        migrations: Vec<Migration>,
        seeds: Vec<Seed>,
    },
}

impl Source {
    fn load(&self, context: &Context) -> Result<Vec<Migration>, CliError> {
        match self {
            Self::Folder => Ok(read_sql_dir(context.migrations_dir())?),
            Self::Embedded { migrations, .. } => Ok(migrations.clone()),
        }
    }
}

pub(crate) async fn execute(command: &MigrationCommand, context: &Context, source: &Source) -> Result<(), CliError> {
    match command {
        MigrationCommand::Create { name, timestamp, rust } => create::create(context, name, *timestamp, *rust),
        MigrationCommand::Fix => fix::fix(context).await,
        MigrationCommand::Run {
            seed,
            allow_unordered,
            ignore_checksum,
        } => {
            // The seeds are read first, so a bad seed fails before the migrations change anything.
            let seeds = if *seed {
                Some(seed::load(context, source, None)?)
            } else {
                None
            };
            refuse_a_pooler(context)?;
            let migrator = migrator(context, source, *allow_unordered, *ignore_checksum).await?;
            let applied = migrator.migrate_to_latest().await?;
            nothing_ran(&applied, "nothing to migrate");
            match seeds {
                Some(seeds) => seed::apply(&context.open().await?, &seeds).await,
                None => Ok(()),
            }
        }
        MigrationCommand::Rollback {
            step,
            to,
            ignore_checksum,
            force,
        } => {
            refuse_a_pooler(context)?;
            guard::confirm(&context.target()?, "roll back migrations of the database", *force)?;
            let migrator = migrator(context, source, false, *ignore_checksum).await?;
            if let (None, Some(name)) = (step, to) {
                // `migrate_to` applies a pending target; a rollback never applies anything.
                let status = migrator.status().await?;
                if status
                    .iter()
                    .any(|entry| entry.name == *name && entry.state == MigrationState::Pending)
                {
                    return Err(CliError::Invalid(format!(
                        "cannot roll back to `{name}`: it is not applied; `--to` names a migration that stays applied"
                    )));
                }
            }
            let undone = match (step, to) {
                (Some(steps), _) => migrator.migrate_down(*steps).await?,
                (None, Some(name)) => migrator.migrate_to(name).await?,
                (None, None) => migrator.rollback_batch().await?,
            };
            nothing_ran(&undone, "nothing to roll back");
            Ok(())
        }
        MigrationCommand::Reset { force, ignore_checksum } => {
            refuse_a_pooler(context)?;
            guard::confirm(&context.target()?, "roll back every migration of the database", *force)?;
            let migrator = migrator(context, source, false, *ignore_checksum).await?;
            nothing_ran(&migrator.reset().await?, "nothing to roll back");
            Ok(())
        }
        MigrationCommand::Status => {
            let migrator = migrator(context, source, false, false).await?;
            print_status(&migrator.status().await?);
            Ok(())
        }
        MigrationCommand::Fresh { seed, force } => {
            // The files are read first, so a bad folder fails before anything is dropped.
            let migrations = source.load(context)?;
            let seeds = if *seed {
                Some(seed::load(context, source, None)?)
            } else {
                None
            };
            // The migrator refuses too, but only after the tables are gone.
            refuse_a_pooler(context)?;
            guard::confirm(&context.target()?, "drop every table and view of the database", *force)?;
            let session = context.open().await?;
            database::drop_everything(&session, context.migration_table()).await?;
            let migrator = build(context, &session.db, migrations, false, false);
            nothing_ran(&migrator.migrate_to_latest().await?, "nothing to migrate");
            match seeds {
                Some(seeds) => seed::apply(&session, &seeds).await,
                None => Ok(()),
            }
        }
    }
}

/// Applies every pending migration, as `migration:run` does.
pub(crate) async fn migrate(context: &Context, source: &Source) -> Result<(), CliError> {
    let migrator = migrator(context, source, false, false).await?;
    nothing_ran(&migrator.migrate_to_latest().await?, "nothing to migrate");
    Ok(())
}

/// Fails when the URL names a transaction pooler, which cannot hold the migration lock. Every command
/// that migrates calls it before it asks, connects, or drops anything. Only Postgres has such
/// poolers: `transaction_pooler` in the config names one, and the driver recognizes Neon's by the host.
pub(crate) fn refuse_a_pooler(context: &Context) -> Result<(), CliError> {
    // Without the driver there is no pooler to ask about: the command goes on to its own checks, and
    // opening the database names the missing feature.
    if !cfg!(feature = "postgres") {
        return Ok(());
    }
    let Target::Postgres(url) = context.target()? else {
        return Ok(());
    };
    if open_postgres(&url, context.config_dir(), context.transaction_pooler())?
        .driver
        .keeps_session()
    {
        return Ok(());
    }
    Err(CliError::Config(format!(
        "cannot migrate through {}: it is a transaction pooler, which does not keep the session that holds the migration lock; pass the direct connection string of the database in `--database-url` (on Neon, the one without `-pooler` in the host)",
        PostgresAddress::parse(&url).host_label()
    )))
}

/// A migrator over the migration files, wired to print one line per migration as it finishes.
/// The files are read before the database opens, so a bad folder fails without connecting.
async fn migrator(
    context: &Context,
    source: &Source,
    allow_unordered: bool,
    ignore_checksum: bool,
) -> Result<Migrator, CliError> {
    let migrations = source.load(context)?;
    let db = context.connect().await?;
    Ok(build(context, &db, migrations, allow_unordered, ignore_checksum))
}

fn build(
    context: &Context,
    db: &Kiseri,
    migrations: Vec<Migration>,
    allow_unordered: bool,
    ignore_checksum: bool,
) -> Migrator {
    Migrator::new(db, migrations)
        .table(context.migration_table())
        .allow_unordered(context.allow_unordered() || allow_unordered)
        .ignore_checksum(ignore_checksum)
        .on_migrated(report)
}

fn report(result: &MigrationResult) {
    let verb = match result.direction {
        MigrationDirection::Up => "migrated",
        MigrationDirection::Down => "rolled back",
    };
    let _ = writeln!(io::stdout(), "{verb}  {}  ({} ms)", result.name, result.duration.as_millis());
}

fn nothing_ran(results: &[MigrationResult], message: &str) {
    if results.is_empty() {
        let _ = writeln!(io::stdout(), "{message}");
    }
}

/// A table of every migration: name, state, batch, and when it ran.
fn print_status(rows: &[MigrationStatus]) {
    let mut out = io::stdout().lock();
    if rows.is_empty() {
        let _ = writeln!(out, "no migrations");
        return;
    }
    let cells: Vec<[String; 4]> = rows
        .iter()
        .map(|row| {
            [
                row.name.clone(),
                state_label(row.state).to_owned(),
                row.batch.map_or_else(|| "-".to_owned(), |batch| batch.to_string()),
                row.executed_at.clone().unwrap_or_else(|| "-".to_owned()),
            ]
        })
        .collect();
    let header = ["name", "state", "batch", "applied at"];
    let widths: [usize; 3] = std::array::from_fn(|col| {
        cells
            .iter()
            .map(|row| row[col].chars().count())
            .chain([header[col].len()])
            .max()
            .unwrap_or(0)
    });
    let mut line = |row: &[String; 4]| {
        let _ = writeln!(
            out,
            "{:<w0$}  {:<w1$}  {:<w2$}  {}",
            row[0],
            row[1],
            row[2],
            row[3],
            w0 = widths[0],
            w1 = widths[1],
            w2 = widths[2]
        );
    };
    line(&header.map(str::to_owned));
    cells.iter().for_each(line);
}

fn state_label(state: MigrationState) -> &'static str {
    match state {
        MigrationState::Applied => "applied",
        MigrationState::Pending => "pending",
        MigrationState::Changed => "changed",
        MigrationState::Missing => "missing",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_labels_are_the_words_the_docs_use() {
        assert_eq!(state_label(MigrationState::Applied), "applied");
        assert_eq!(state_label(MigrationState::Pending), "pending");
        assert_eq!(state_label(MigrationState::Changed), "changed");
        assert_eq!(state_label(MigrationState::Missing), "missing");
    }
}
