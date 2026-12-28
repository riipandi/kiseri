//! Procedural macros for `kiseri`: `#[derive(FromRow)]`, `#[derive(Table)]`, `migrations!`, and `seeds!`. Use them through `kiseri`'s
//! `macros` feature rather than depending on this crate directly.
//!
//! The generated code names the core crate as `::kiseri`.

mod from_row;
mod migrations;
mod seeds;
mod table;

use proc_macro::TokenStream;

/// Derives `kiseri::FromRow` for a struct with named fields: each field is read from the column of
/// the same name with `Row::get`.
///
/// ```ignore
/// #[derive(FromRow)]
/// #[kiseri(rename_all = "camelCase")]
/// struct Wizard {
///     first_name: String,                 // column `firstName`
///     #[kiseri(rename = "house")]
///     house_name: Option<String>,         // column `house`
///     #[kiseri(default)]
///     owl: String,                        // `String::default()` when the column is missing
///     #[kiseri(try_from = "i64")]
///     year: u8,                           // read as i64, then `u8::try_from`
///     #[kiseri(json)]
///     spells: Vec<String>,                // a JSON column, needs Kiseri's `json` feature
///     #[kiseri(flatten)]
///     wand: Wand,                         // another `FromRow` type read from the same row
/// }
/// ```
///
/// Container attribute: `rename_all` is one of `"snake_case"`, `"lowercase"`, `"UPPERCASE"`,
/// `"camelCase"`, `"PascalCase"`, `"SCREAMING_SNAKE_CASE"`, `"kebab-case"`.
///
/// Field attributes: `rename = "column"`, `default`, `flatten`, `try_from = "Type"`, `json`.
/// `flatten` combines only with `default`, and `json` and `try_from` exclude each other.
///
/// Since v0.1.0.
#[proc_macro_derive(FromRow, attributes(kiseri))]
pub fn derive_from_row(input: TokenStream) -> TokenStream {
    match syn::parse::<syn::DeriveInput>(input).and_then(|input| from_row::expand(&input)) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.into_compile_error().into(),
    }
}

/// Derives `kiseri::table::Table` for a struct with named fields, and the handles that builders take
/// in place of a table and column name: `Wizard::TABLE` and one constant per field (`Wizard::FIRST_NAME`
/// for `first_name`), each a `kiseri::table::Column` that knows the Rust type of its values. It also
/// derives `kiseri::FromRow`, so `execute_as::<Wizard>()` works; do not derive `FromRow` as well.
///
/// ```ignore
/// use kiseri::table::Table;
///
/// #[derive(Table)]
/// #[kiseri(table = "wizard", schema = "hogwarts")]
/// struct Wizard {
///     id: i64,
///     first_name: String,
///     #[kiseri(rename = "house")]
///     house_id: Option<i64>,
/// }
///
/// // select "hogwarts"."wizard"."first_name" from "hogwarts"."wizard" where "hogwarts"."wizard"."id" = $1
/// db.select_from(Wizard::TABLE)
///     .select(Wizard::FIRST_NAME)
///     .and_where(Wizard::ID, "=", 7);
/// ```
///
/// It also writes the structs for writes. `NewWizard` is a row to insert, `WizardPatch` the columns of
/// an update to change; each field holds the type its column holds (the `try_from` source type, and a
/// `serde_json::Value` for a `json` field, which the caller serializes). `NewWizard` and a `Vec` of
/// them are `IntoRows` (`insert_into(Wizard::TABLE).values(rows)`); every `WizardPatch` field is an
/// `Option`, only the `Some` ones are set (`update_table(..).set_from(patch)`), and a patch with none
/// fails `compile()` with `EmptyUpdate`. Both structs, and their fields, have the visibility of the
/// struct, and derive `Debug`, `Clone`, and `PartialEq` (the patch also `Default`), so the field types
/// need them too.
///
/// - `#[kiseri(generated)]` marks a column the database writes (an identity or a computed column): it
///   is left out of `NewWizard`, and out of `WizardPatch` unless it is also `#[kiseri(updatable)]`.
/// - `#[kiseri(db_default)]` marks a column that has a default: its `NewWizard` field is an `Option`,
///   and `None` leaves the column out of a one-row insert, or writes `default` in a row of several that
///   differ (SQLite writes that `default` as `null`, as Kysely does, so a `not null` column with a default
///   needs the same value in every row there). On a nullable
///   column the field is an `Option<Option<_>>`: `Some(None)` writes `null`.
///
/// Container attributes: `table = "name"` (the default is the struct name in snake case, not
/// pluralized: `WizardHouse` is `wizard_house`), `schema = "name"`, and `rename_all` as for `FromRow`.
/// Field attributes are those of `FromRow`: `rename`, `default`, `flatten`, `try_from`, and `json`, and `generated`, `db_default`, and `updatable`. A
/// `flatten` field reads another struct's columns and gets no handle; a `try_from = "Type"` field's
/// handle holds `Type`, the type the column is read as. The constants have the visibility of the
/// struct. The struct cannot be generic and two fields cannot name one column. A field named `table` is an
/// error, because `TABLE` is the handle of the table: name the field otherwise and keep the column
/// with `#[kiseri(rename = "table")]`.
///
/// Since v0.1.0.
#[proc_macro_derive(Table, attributes(kiseri))]
pub fn derive_table(input: TokenStream) -> TokenStream {
    match syn::parse::<syn::DeriveInput>(input).and_then(|input| table::expand(&input)) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.into_compile_error().into(),
    }
}

/// Embeds the migrations of a folder at compile time, as a `Vec<kiseri::migration::Migration>`:
/// `Migrator::new(&db, kiseri::migrations!("migrations"))`.
///
/// The path is relative to the manifest of the crate that calls the macro (`CARGO_MANIFEST_DIR`),
/// so the same folder works from the application and from a CLI that runs its binary. A path that
/// leaves the crate after normalization, and a symlink folder or file, are compile errors. Each
/// `<version>_<name>.sql` file becomes a SQL migration with its text embedded. Each
/// `<version>_<name>.rs` file is mounted as a module and must define
/// `pub async fn up(db: &kiseri::QueryCreator) -> kiseri::Result<()>`; it may define a `down` with
/// the same signature, and `pub const TRANSACTION: bool = false;` to run outside a transaction.
/// Other files are ignored. A file name that does not parse, two files with one version, and a
/// Rust file without `up` are compile errors that name the file.
///
/// The text of every file is embedded, so an edit rebuilds the crate and the checksum is the
/// file's. A file added to the folder is not seen until the crate rebuilds for another reason,
/// because tracking a folder from a macro is unstable on Rust 1.100; add
/// `println!("cargo:rerun-if-changed=migrations");` to the crate's `build.rs`.
///
/// Since v0.1.0.
#[proc_macro]
pub fn migrations(input: TokenStream) -> TokenStream {
    match syn::parse::<syn::LitStr>(input).and_then(|dir| migrations::expand(&dir)) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.into_compile_error().into(),
    }
}

/// Embeds the seeds of a folder at compile time, as a `Vec<kiseri::migration::Seed>` in file name
/// order: `kiseri_cli::run(kiseri::migrations!("migrations"), kiseri::seeds!("seeds"))`.
///
/// The path is relative to the manifest of the crate that calls the macro (`CARGO_MANIFEST_DIR`).
/// A path that leaves the crate after normalization, and a symlink folder or file, are compile
/// errors. Each `<name>.sql` file becomes a SQL seed with its text embedded. Each `<name>.rs` file is
/// mounted as a module and must define
/// `pub async fn seed(db: &kiseri::QueryCreator) -> kiseri::Result<()>`. Other files and names
/// that start with `.` are ignored. An unreadable folder or file, a Rust file without that
/// function, and a `.sql` and an `.rs` file of one name are compile errors that name the file.
///
/// The text of a SQL file is embedded, so an edit rebuilds the crate; a file added to the folder
/// is not seen until the crate rebuilds for another reason, because tracking a folder from a
/// macro is unstable on Rust 1.100. Add `println!("cargo:rerun-if-changed=seeds");` to the
/// crate's `build.rs`.
///
/// Since v0.1.0.
#[proc_macro]
pub fn seeds(input: TokenStream) -> TokenStream {
    match syn::parse::<syn::LitStr>(input).and_then(|dir| seeds::expand(&dir)) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.into_compile_error().into(),
    }
}
