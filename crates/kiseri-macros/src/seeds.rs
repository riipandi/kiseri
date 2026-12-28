//! Expansion of `seeds!`.
//!
//! The macro reads the folder at compile time and expands to a `Vec<Seed>` in file name order. A
//! SQL file becomes `Seed::sql(name, include_str!(file))`. A Rust file is mounted as a module with
//! `#[path]` (which also makes an edit rebuild the crate) and its `seed` function wrapped into a
//! function pointer that boxes its future. A new file in the folder is not noticed until the crate
//! is rebuilt for another reason, so a `build.rs` carries `cargo:rerun-if-changed=seeds`.

use std::path::{Path, PathBuf};

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{Error, Item, LitStr, Result, Visibility};

use crate::migrations::path_literal;

struct Entry {
    file: String,
    path: PathBuf,
    rust: bool,
}

/// Expands `seeds!("<dir>")` for the crate whose manifest is in `CARGO_MANIFEST_DIR`.
pub(crate) fn expand(dir: &LitStr) -> Result<TokenStream> {
    expand_dir(&crate::migrations::confined_crate_dir(&dir.value(), dir.span())?, dir.span())
}

/// Expands the folder `root`; `span` is where compile errors point.
pub(crate) fn expand_dir(root: &Path, span: Span) -> Result<TokenStream> {
    let entries = read_entries(root, span)?;
    let mut items = Vec::new();
    let mut seeds = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let path = path_literal(&entry.path, span)?;
        let file = &entry.file;
        if entry.rust {
            let module = format_ident!("__kiseri_seed_{index}");
            let run = format_ident!("__kiseri_run_{index}");
            // The function is `pub` for the wrapper one level up, in a module nobody else sees, so a crate
            // that denies `unreachable_pub` would otherwise reject its own seed files. Two calls of the
            // macro mount the same file twice, which clippy flags.
            items.push(quote! {
                #[allow(unreachable_pub, clippy::duplicate_mod)]
                #[path = #path]
                mod #module;
                fn #run<'a>(
                    db: &'a ::kiseri::QueryCreator,
                ) -> ::kiseri::driver::BoxFuture<'a, ::kiseri::Result<()>> {
                    ::std::boxed::Box::pin(#module::seed(db))
                }
            });
            seeds.push(quote! { ::kiseri::migration::Seed::rust(#file, #run) });
        } else {
            seeds.push(quote! { ::kiseri::migration::Seed::sql(#file, ::std::include_str!(#path)) });
        }
    }
    Ok(quote! {{
        #(#items)*
        ::std::vec![#(#seeds),*]
    }})
}

fn read_entries(root: &Path, span: Span) -> Result<Vec<Entry>> {
    crate::migrations::refuse_symlink(root, span)?;
    let read = std::fs::read_dir(root)
        .map_err(|error| Error::new(span, format!("cannot read the seed folder `{}`: {error}", root.display())))?;
    let mut entries = Vec::new();
    for entry in read {
        let path = entry
            .map_err(|error| Error::new(span, format!("cannot read `{}`: {error}", root.display())))?
            .path();
        crate::migrations::refuse_symlink(&path, span)?;
        let Some(file) = path.file_name().and_then(|name| name.to_str()).map(str::to_owned) else {
            continue;
        };
        let rust = file.ends_with(".rs");
        if file.starts_with('.') || !path.is_file() || !(rust || file.ends_with(".sql")) {
            continue;
        }
        if rust {
            inspect_rust(&path, &file, span)?;
        } else {
            // The text is embedded as it is, so an unreadable file would fail at `include_str!` with a
            // message that names no seed.
            std::fs::read_to_string(&path)
                .map_err(|error| Error::new(span, format!("seed file `{file}`: cannot read it: {error}")))?;
        }
        entries.push(Entry { file, path, rust });
    }
    entries.sort_by(|a, b| a.file.cmp(&b.file));
    let stem = |file: &str| {
        file.rsplit_once('.')
            .map_or(file.to_owned(), |(stem, _)| stem.to_owned())
    };
    if let Some(pair) = entries
        .windows(2)
        .find(|pair| stem(&pair[0].file) == stem(&pair[1].file))
    {
        return Err(Error::new(
            span,
            format!(
                "seed files `{}` and `{}` have the same name `{}`",
                pair[0].file,
                pair[1].file,
                stem(&pair[0].file)
            ),
        ));
    }
    Ok(entries)
}

/// Reads a Rust seed file for the function it must define.
fn inspect_rust(path: &Path, file: &str, span: Span) -> Result<()> {
    let fail = |message: String| Error::new(span, format!("seed file `{file}`: {message}"));
    let text = std::fs::read_to_string(path).map_err(|error| fail(format!("cannot read it: {error}")))?;
    let syntax = syn::parse_file(&text).map_err(|error| fail(format!("cannot parse it: {error}")))?;
    let signature = "`seed` must be `pub async fn seed(db: &kiseri::QueryCreator) -> kiseri::Result<()>`";
    for item in &syntax.items {
        if let Item::Fn(function) = item
            && function.sig.ident == "seed"
        {
            if !matches!(function.vis, Visibility::Public(_)) || function.sig.asyncness.is_none() {
                return Err(fail(String::from(signature)));
            }
            return Ok(());
        }
    }
    Err(fail(String::from(
        "it defines no `pub async fn seed(db: &kiseri::QueryCreator) -> kiseri::Result<()>`",
    )))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A folder under the system temp dir, removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("kiseri-macros-seeds-{}-{test}", std::process::id()));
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

    const SEED: &str = "pub async fn seed(db: &kiseri::QueryCreator) -> kiseri::Result<()> { Ok(()) }\n";

    #[test]
    fn expands_sql_and_rust_files_in_file_name_order() {
        let dir = Scratch::new("order");
        dir.file("b_wizards.rs", SEED);
        dir.file("c_spells.sql", "select 1;\n");
        dir.file("a_houses.sql", "select 1;\n");
        dir.file("README.md", "ignored");
        dir.file(".hidden.sql", "ignored");
        let tokens = dir.expand().unwrap();
        let list = &tokens[tokens.find("vec !").unwrap()..];
        let position = |name: &str| list.find(name).unwrap();
        assert!(position("a_houses.sql") < position("b_wizards.rs"));
        assert!(position("b_wizards.rs") < position("c_spells.sql"));
        assert!(!tokens.contains(".hidden") && !tokens.contains("README"));
        assert!(tokens.contains("Seed :: sql") && tokens.contains("Seed :: rust"));
    }

    #[test]
    fn an_empty_folder_is_an_empty_list() {
        let dir = Scratch::new("empty");
        assert!(dir.expand().unwrap().contains("vec ! []"));
    }

    #[test]
    fn a_rust_file_must_define_a_public_async_seed() {
        let missing = Scratch::new("no-seed");
        missing.file("a_wizards.rs", "pub async fn up(db: &kiseri::QueryCreator) {}\n");
        assert!(missing.error().contains("defines no `pub async fn seed"));

        let private = Scratch::new("private-seed");
        private.file("a_wizards.rs", "async fn seed(db: &kiseri::QueryCreator) {}\n");
        assert!(private.error().contains("`seed` must be `pub async fn seed"));

        let blocking = Scratch::new("sync-seed");
        blocking.file("a_wizards.rs", "pub fn seed(db: &kiseri::QueryCreator) {}\n");
        assert!(blocking.error().contains("`seed` must be `pub async fn seed"));
    }

    #[test]
    fn a_rust_file_that_does_not_parse_names_the_file() {
        let dir = Scratch::new("syntax");
        dir.file("a_wizards.rs", "pub async fn seed( {\n");
        let error = dir.error();
        assert!(error.contains("a_wizards.rs") && error.contains("cannot parse"), "{error}");
    }

    #[test]
    fn a_file_that_cannot_be_read_names_the_file() {
        let dir = Scratch::new("unreadable");
        dir.file("a_houses.sql", "select 1;\n");
        // Not UTF-8: `include_str!` and the parser both refuse it, so the macro says so first.
        fs::write(dir.0.join("b_wizards.sql"), [0xff, 0xfe, 0x00]).unwrap();
        let error = dir.error();
        assert!(error.contains("b_wizards.sql") && error.contains("cannot read it"), "{error}");
    }

    #[test]
    fn two_files_with_one_name_are_an_error() {
        let dir = Scratch::new("duplicate");
        dir.file("a_houses.sql", "select 1;\n");
        dir.file("a_houses.rs", SEED);
        let error = dir.error();
        assert!(
            error.contains("a_houses.rs") && error.contains("a_houses.sql") && error.contains("same name"),
            "{error}"
        );
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let dir = Scratch::new("missing");
        let error = expand_dir(&dir.0.join("nowhere"), Span::call_site())
            .unwrap_err()
            .to_string();
        assert!(error.contains("cannot read the seed folder"), "{error}");
    }

    #[test]
    fn a_folder_that_leaves_the_crate_is_an_error() {
        let error = expand(&LitStr::new("../outside-kiseri-macros-seeds", Span::call_site()))
            .unwrap_err()
            .to_string();
        assert!(error.contains("leaves the crate"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_folder_is_an_error() {
        let dir = Scratch::new("symlink-folder");
        let target = Scratch::new("symlink-folder-target");
        target.file("a_houses.sql", "select 1;\n");
        let link = dir.0.join("seeds");
        std::os::unix::fs::symlink(&target.0, &link).unwrap();
        let error = expand_dir(&link, Span::call_site()).unwrap_err().to_string();
        assert!(error.contains("symlink"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_file_is_an_error() {
        let dir = Scratch::new("symlink-file");
        dir.file("a_houses.sql", "select 1;\n");
        let outside = Scratch::new("symlink-file-target");
        outside.file("b_wizards.sql", "select 1;\n");
        std::os::unix::fs::symlink(outside.0.join("b_wizards.sql"), dir.0.join("b_wizards.sql")).unwrap();
        let error = dir.error();
        assert!(error.contains("symlink"), "{error}");
    }
}
