//! Expansion of `migrations!`.
//!
//! The macro reads the folder at compile time and expands to a `Vec<Migration>`. A SQL file
//! becomes `Migration::sql(name, include_str!(file))`. A Rust file is mounted as a module with
//! `#[path]`, its `up` and `down` wrapped into function pointers that box their futures, and its
//! text embedded with `include_str!` for the checksum, so an edit recompiles the crate. A new file
//! in the folder is not noticed until the crate is rebuilt for another reason: `proc_macro`'s
//! tracked paths are unstable on Rust 1.100 (rust-lang/rust#99515), so a `build.rs` carries
//! `cargo:rerun-if-changed=migrations`.

use std::path::{Component, Path, PathBuf};

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{Error, Expr, Item, Lit, LitStr, Result, Visibility};

/// The longest name the migration table holds.
const MAX_NAME_LENGTH: usize = 255;

/// What a Rust migration file defines.
struct RustFile {
    has_down: bool,
    has_transaction: bool,
}

enum Kind {
    Sql,
    Rust(RustFile),
}

struct Entry {
    file: String,
    version: u64,
    path: PathBuf,
    kind: Kind,
}

/// Expands `migrations!("<dir>")` for the crate whose manifest is in `CARGO_MANIFEST_DIR`.
pub(crate) fn expand(dir: &LitStr) -> Result<TokenStream> {
    expand_dir(&confined_crate_dir(&dir.value(), dir.span())?, dir.span())
}

/// The folder `dir` inside the crate that is compiling, after normalization. A path that leaves
/// the crate, or a symlink, is refused.
pub(crate) fn confined_crate_dir(dir: &str, span: Span) -> Result<PathBuf> {
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|_| Error::new(span, "CARGO_MANIFEST_DIR is not set; build with cargo"))?;
    confine_to_root(Path::new(&manifest), dir, span)
}

fn confine_to_root(root: &Path, dir: &str, span: Span) -> Result<PathBuf> {
    let root = std::fs::canonicalize(root)
        .map_err(|error| Error::new(span, format!("cannot read the crate folder `{}`: {error}", root.display())))?;
    let joined = root.join(dir);
    refuse_symlink(&joined, span)?;
    let resolved = resolve_path(&joined, span)?;
    if !resolved.starts_with(&root) {
        return Err(Error::new(
            span,
            format!("the folder `{dir}` leaves the crate `{}`", root.display()),
        ));
    }
    Ok(resolved)
}

fn resolve_path(path: &Path, span: Span) -> Result<PathBuf> {
    if path.exists() {
        return std::fs::canonicalize(path)
            .map_err(|error| Error::new(span, format!("cannot read `{}`: {error}", path.display())));
    }
    let absolute = std::path::absolute(path)
        .map_err(|error| Error::new(span, format!("cannot read `{}`: {error}", path.display())))?;
    Ok(normalize(&absolute))
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => out.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
        }
    }
    out
}

pub(crate) fn refuse_symlink(path: &Path, span: Span) -> Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(Error::new(
            span,
            format!("`{}` is a symlink; use a real folder or file", path.display()),
        )),
        _ => Ok(()),
    }
}

/// Expands the folder `root`; `span` is where compile errors point.
pub(crate) fn expand_dir(root: &Path, span: Span) -> Result<TokenStream> {
    let entries = read_entries(root, span)?;
    let mut items = Vec::new();
    let mut migrations = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let path = path_literal(&entry.path, span)?;
        let file = &entry.file;
        match &entry.kind {
            Kind::Sql => {
                migrations.push(quote! { ::kiseri::migration::Migration::sql(#file, ::std::include_str!(#path)) })
            }
            Kind::Rust(rust) => {
                let module = format_ident!("__kiseri_migration_{index}");
                let up = format_ident!("__kiseri_up_{index}");
                let wrap = |name: &syn::Ident, function: &str| {
                    let function = format_ident!("{function}");
                    quote! {
                        fn #name<'a>(
                            db: &'a ::kiseri::QueryCreator,
                        ) -> ::kiseri::driver::BoxFuture<'a, ::kiseri::Result<()>> {
                            ::std::boxed::Box::pin(#module::#function(db))
                        }
                    }
                };
                // The functions are `pub` for the wrappers one level up, in a module nobody else sees, so a
                // crate that denies `unreachable_pub` would otherwise reject its own migration files. Two
                // calls of the macro mount the same file twice, which clippy flags.
                items.push(quote! {
                    #[allow(unreachable_pub, clippy::duplicate_mod)]
                    #[path = #path]
                    mod #module;
                });
                items.push(wrap(&up, "up"));
                let mut migration = quote! {
                    ::kiseri::migration::Migration::rust(#file, ::std::include_str!(#path), #up)
                };
                if rust.has_down {
                    let down = format_ident!("__kiseri_down_{index}");
                    items.push(wrap(&down, "down"));
                    migration = quote! { #migration.down(#down) };
                }
                if rust.has_transaction {
                    migration = quote! { #migration.transaction(#module::TRANSACTION) };
                }
                migrations.push(migration);
            }
        }
    }
    Ok(quote! {{
        #(#items)*
        ::std::vec![#(#migrations),*]
    }})
}

pub(crate) fn path_literal(path: &Path, span: Span) -> Result<LitStr> {
    let text = path
        .to_str()
        .ok_or_else(|| Error::new(span, format!("the path `{}` is not valid UTF-8", path.display())))?;
    Ok(LitStr::new(text, span))
}

fn read_entries(root: &Path, span: Span) -> Result<Vec<Entry>> {
    refuse_symlink(root, span)?;
    let read = std::fs::read_dir(root)
        .map_err(|error| Error::new(span, format!("cannot read the migration folder `{}`: {error}", root.display())))?;
    let mut entries = Vec::new();
    for entry in read {
        let path = entry
            .map_err(|error| Error::new(span, format!("cannot read `{}`: {error}", root.display())))?
            .path();
        refuse_symlink(&path, span)?;
        if !path.is_file() {
            continue;
        }
        let Some(file) = path.file_name().and_then(|name| name.to_str()).map(str::to_owned) else {
            continue;
        };
        let is_rust = file.ends_with(".rs");
        if !is_rust && !file.ends_with(".sql") {
            continue;
        }
        let version =
            parse_version(&file).map_err(|message| Error::new(span, format!("migration file `{file}`: {message}")))?;
        let kind = if is_rust {
            Kind::Rust(inspect_rust(&path, &file, span)?)
        } else {
            Kind::Sql
        };
        entries.push(Entry {
            file,
            version,
            path,
            kind,
        });
    }
    entries.sort_by(|a, b| a.version.cmp(&b.version).then_with(|| a.file.cmp(&b.file)));
    if let Some(pair) = entries.windows(2).find(|pair| pair[0].version == pair[1].version) {
        return Err(Error::new(
            span,
            format!(
                "migration files `{}` and `{}` have the same version {}",
                pair[0].file, pair[1].file, pair[0].version
            ),
        ));
    }
    let first_timestamp = entries.iter().find(|entry| entry.version >= TIMESTAMP_FLOOR);
    let first_sequential = entries.iter().find(|entry| entry.version < TIMESTAMP_FLOOR);
    if let (Some(timestamp), Some(sequential)) = (first_timestamp, first_sequential) {
        return Err(Error::new(
            span,
            format!(
                "migration file `{}`: a migration set uses sequence numbers or timestamps, not both (`{}` is a sequence number); \
                 rename one kind, or run `kiseri migration:fix` to renumber the timestamp files into the sequence",
                timestamp.file, sequential.file
            ),
        ));
    }
    Ok(entries)
}

/// The first version written as a UTC `YYYYMMDDHHMMSS` timestamp; the same floor as the runtime
/// check in `kiseri::migration`.
const TIMESTAMP_FLOOR: u64 = 10_000_000_000_000;

/// The version of a file named `<version>_<name>.sql` or `.rs`. The same rules as
/// `kiseri::migration`'s file-name parser, which this crate cannot call: it depends on no Kiseri
/// crate. Both have tests for the same names.
fn parse_version(file: &str) -> std::result::Result<u64, String> {
    let name = file
        .strip_suffix(".sql")
        .or_else(|| file.strip_suffix(".rs"))
        .unwrap_or(file);
    let Some((digits, rest)) = name.split_once('_') else {
        return Err(String::from("expected `<version>_<name>`, with a `_` after the version"));
    };
    if rest.is_empty() {
        return Err(String::from("the name after the version is empty"));
    }
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(String::from("the version before the first `_` must be digits"));
    }
    let version = digits
        .parse::<u64>()
        .ok()
        .filter(|version| (1..=i64::MAX as u64).contains(version))
        .ok_or_else(|| String::from("the version must be an integer of at least 1"))?;
    if name.len() > MAX_NAME_LENGTH {
        return Err(String::from("the name is longer than 255 bytes"));
    }
    Ok(version)
}

/// Reads a Rust migration file for the functions and the constant it must or may define.
fn inspect_rust(path: &Path, file: &str, span: Span) -> Result<RustFile> {
    let fail = |message: String| Error::new(span, format!("migration file `{file}`: {message}"));
    let text = std::fs::read_to_string(path).map_err(|error| fail(format!("cannot read it: {error}")))?;
    let syntax = syn::parse_file(&text).map_err(|error| fail(format!("cannot parse it: {error}")))?;
    let (mut has_up, mut has_down, mut has_transaction) = (false, false, false);
    for item in &syntax.items {
        match item {
            Item::Fn(function) if function.sig.ident == "up" || function.sig.ident == "down" => {
                let name = function.sig.ident.to_string();
                if !matches!(function.vis, Visibility::Public(_)) || function.sig.asyncness.is_none() {
                    return Err(fail(format!(
                        "`{name}` must be `pub async fn {name}(db: &kiseri::QueryCreator) -> kiseri::Result<()>`"
                    )));
                }
                if name == "up" {
                    has_up = true;
                } else {
                    has_down = true;
                }
            }
            Item::Const(constant) if constant.ident == "TRANSACTION" => {
                let is_bool = matches!(&*constant.expr, Expr::Lit(literal) if matches!(literal.lit, Lit::Bool(_)));
                if !matches!(constant.vis, Visibility::Public(_)) || !is_bool {
                    return Err(fail(String::from(
                        "`TRANSACTION` must be `pub const TRANSACTION: bool = true;` or `false`",
                    )));
                }
                has_transaction = true;
            }
            _ => {}
        }
    }
    if !has_up {
        return Err(fail(String::from(
            "it defines no `pub async fn up(db: &kiseri::QueryCreator) -> kiseri::Result<()>`",
        )));
    }
    Ok(RustFile {
        has_down,
        has_transaction,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A folder under the system temp dir, removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("kiseri-macros-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self, name: &str, text: &str) -> &Self {
            fs::write(self.0.join(name), text).unwrap();
            self
        }

        fn expand(&self) -> Result<String> {
            expand_dir(&self.0, Span::call_site()).map(|tokens| tokens.to_string())
        }

        fn error(&self) -> String {
            self.expand().expect_err("the folder is invalid").to_string()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const UP: &str = "pub async fn up(db: &kiseri::QueryCreator) -> kiseri::Result<()> { Ok(()) }\n";

    #[test]
    fn version_rules_match_the_runtime_parser() {
        assert_eq!(parse_version("00000001_create_wizard_table.sql"), Ok(1));
        assert_eq!(parse_version("20261213120000_add_owl.rs"), Ok(20261213120000));
        for file in [
            "create_wizard.sql",
            "00000001.sql",
            "00000001_.sql",
            "_create.sql",
            "00000000_create.sql",
            "1a_create.sql",
            "99999999999999999999999_create.sql",
            "-1_create.sql",
        ] {
            assert!(parse_version(file).is_err(), "{file} should be invalid");
        }
    }

    #[test]
    fn expands_sql_and_rust_files_in_version_order() {
        let dir = Scratch::new("order");
        dir.file("00000002_seed_houses.rs", &format!("{UP}pub async fn down(db: &kiseri::QueryCreator) -> kiseri::Result<()> {{ Ok(()) }}\npub const TRANSACTION: bool = false;\n"));
        dir.file("00000001_create_wizard_table.sql", "-- +kiseri-up\nselect 1;\n");
        dir.file("README.md", "ignored");
        let tokens = dir.expand().unwrap();
        let list = &tokens[tokens.find("vec !").unwrap()..];
        assert!(list.find("00000001_create_wizard_table.sql").unwrap() < list.find("00000002_seed_houses.rs").unwrap());
        assert!(tokens.contains("Migration :: sql"));
        assert!(tokens.contains(". down (__kiseri_down_1)"));
        assert!(tokens.contains(". transaction (__kiseri_migration_1 :: TRANSACTION)"));
    }

    #[test]
    fn a_mix_of_sequence_numbers_and_timestamps_is_an_error() {
        let dir = Scratch::new("mixed");
        dir.file("00000001_create_wizard.sql", "-- +kiseri-up\nselect 1;\n");
        dir.file("20261213120000_add_owl.sql", "-- +kiseri-up\nselect 1;\n");
        let error = dir.expand().unwrap_err().to_string();
        assert!(
            error.contains("20261213120000_add_owl.sql")
                && error.contains("00000001_create_wizard.sql")
                && error.contains("not both"),
            "{error}"
        );
    }

    #[test]
    fn a_rust_file_without_down_or_transaction_adds_neither() {
        let dir = Scratch::new("plain");
        dir.file("00000001_seed_houses.rs", UP);
        let tokens = dir.expand().unwrap();
        assert!(!tokens.contains("__kiseri_down_0"));
        assert!(!tokens.contains(". transaction"));
    }

    #[test]
    fn a_bad_file_name_names_the_file() {
        let dir = Scratch::new("bad-name");
        dir.file("create_wizard.sql", "-- +kiseri-up\nselect 1;\n");
        let error = dir.error();
        assert!(error.contains("create_wizard.sql"), "{error}");
    }

    #[test]
    fn a_duplicate_version_names_both_files() {
        let dir = Scratch::new("duplicate");
        dir.file("00000001_create_wizard.sql", "-- +kiseri-up\nselect 1;\n");
        dir.file("1_create_house.rs", UP);
        let error = dir.error();
        assert!(
            error.contains("00000001_create_wizard.sql") && error.contains("1_create_house.rs"),
            "{error}"
        );
    }

    #[test]
    fn a_rust_file_must_define_a_public_async_up() {
        let missing = Scratch::new("no-up");
        missing.file("00000001_seed.rs", "pub async fn down(db: &kiseri::QueryCreator) {}\n");
        assert!(missing.error().contains("defines no `pub async fn up"));

        let private = Scratch::new("private-up");
        private.file("00000001_seed.rs", "async fn up(db: &kiseri::QueryCreator) {}\n");
        assert!(private.error().contains("`up` must be `pub async fn up"));

        let blocking = Scratch::new("sync-up");
        blocking.file("00000001_seed.rs", "pub fn up(db: &kiseri::QueryCreator) {}\n");
        assert!(blocking.error().contains("`up` must be `pub async fn up"));
    }

    #[test]
    fn transaction_must_be_a_public_bool_literal() {
        let dir = Scratch::new("transaction");
        dir.file("00000001_seed.rs", &format!("{UP}const TRANSACTION: bool = false;\n"));
        assert!(dir.error().contains("`TRANSACTION` must be"));
        dir.file("00000001_seed.rs", &format!("{UP}pub const TRANSACTION: bool = !true;\n"));
        assert!(dir.error().contains("`TRANSACTION` must be"));
    }

    #[test]
    fn a_rust_file_that_does_not_parse_names_the_file() {
        let dir = Scratch::new("syntax");
        dir.file("00000001_seed.rs", "pub async fn up( {\n");
        let error = dir.error();
        assert!(error.contains("00000001_seed.rs") && error.contains("cannot parse"), "{error}");
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let dir = Scratch::new("missing");
        let error = expand_dir(&dir.0.join("nowhere"), Span::call_site())
            .unwrap_err()
            .to_string();
        assert!(error.contains("cannot read the migration folder"), "{error}");
    }

    #[test]
    fn a_folder_that_leaves_the_crate_is_an_error() {
        let error = expand(&LitStr::new("../outside-kiseri-macros", Span::call_site()))
            .unwrap_err()
            .to_string();
        assert!(error.contains("leaves the crate"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_folder_is_an_error() {
        let dir = Scratch::new("symlink-folder");
        let target = Scratch::new("symlink-folder-target");
        target.file("00000001_create_wizard.sql", "-- +kiseri-up\nselect 1;\n");
        let link = dir.0.join("migrations");
        std::os::unix::fs::symlink(&target.0, &link).unwrap();
        let error = expand_dir(&link, Span::call_site()).unwrap_err().to_string();
        assert!(error.contains("symlink"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_file_is_an_error() {
        let dir = Scratch::new("symlink-file");
        dir.file("00000001_create_wizard.sql", "-- +kiseri-up\nselect 1;\n");
        let outside = Scratch::new("symlink-file-target");
        outside.file("00000002_add_house.sql", "-- +kiseri-up\nselect 1;\n");
        std::os::unix::fs::symlink(outside.0.join("00000002_add_house.sql"), dir.0.join("00000002_add_house.sql"))
            .unwrap();
        let error = dir.error();
        assert!(error.contains("symlink"), "{error}");
    }
}
