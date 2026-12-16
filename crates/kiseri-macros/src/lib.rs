//! Procedural macros for `kiseri`: `#[derive(FromRow)]`, `migrations!`, and `seeds!`. Use them through `kiseri`'s
//! `macros` feature rather than depending on this crate directly.
//!
//! The generated code names the core crate as `::kiseri`.

mod from_row;
mod migrations;
mod seeds;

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

/// Embeds the migrations of a folder at compile time, as a `Vec<kiseri::migration::Migration>`:
/// `Migrator::new(&db, kiseri::migrations!("migrations"))`.
///
/// The path is relative to the manifest of the crate that calls the macro (`CARGO_MANIFEST_DIR`),
/// so the same folder works from the application and from a CLI that runs its binary. Each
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
/// Each `<name>.sql` file becomes a SQL seed with its text embedded. Each `<name>.rs` file is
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
