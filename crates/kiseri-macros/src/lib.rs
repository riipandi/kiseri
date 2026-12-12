//! Procedural macros for `kiseri`: `#[derive(FromRow)]` and `migrations!`. Use them through `kiseri`'s
//! `derive` feature rather than depending on this crate directly.
//!
//! Only `#[derive(FromRow)]` exists so far; the generated code names the core crate as `::kiseri`.

mod from_row;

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
///     spells: Vec<String>,                // a JSON column, needs kiseri's `json` feature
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
