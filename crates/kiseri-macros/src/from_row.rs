//! Expansion of `#[derive(FromRow)]`.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Field, Fields, LitStr, Result, Type};

/// How a field's column is read.
enum Read {
    Plain,
    Flatten,
    Json,
    TryFrom(Box<Type>),
}

#[derive(Clone, Copy)]
enum RenameAll {
    Snake,
    Lower,
    Upper,
    Camel,
    Pascal,
    ScreamingSnake,
    Kebab,
}

impl RenameAll {
    fn parse(lit: &LitStr) -> Result<Self> {
        Ok(match lit.value().as_str() {
            "snake_case" => Self::Snake,
            "lowercase" => Self::Lower,
            "UPPERCASE" => Self::Upper,
            "camelCase" => Self::Camel,
            "PascalCase" => Self::Pascal,
            "SCREAMING_SNAKE_CASE" => Self::ScreamingSnake,
            "kebab-case" => Self::Kebab,
            _ => {
                return Err(Error::new_spanned(
                    lit,
                    "unknown rename_all rule; expected \"snake_case\", \"lowercase\", \"UPPERCASE\", \
                     \"camelCase\", \"PascalCase\", \"SCREAMING_SNAKE_CASE\" or \"kebab-case\"",
                ));
            }
        })
    }

    /// Applies the rule to a Rust field name, which is snake_case by convention: `lowercase` and
    /// `UPPERCASE` change case only and keep the underscores, as SQLx does.
    fn apply(self, field: &str) -> String {
        let words = || field.split('_').filter(|word| !word.is_empty());
        let capitalized = |word: &str| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars.flat_map(char::to_lowercase)).collect())
                .unwrap_or_default()
        };
        match self {
            Self::Snake => words().map(str::to_lowercase).collect::<Vec<_>>().join("_"),
            Self::Lower => field.to_lowercase(),
            Self::Upper => field.to_uppercase(),
            Self::Camel => words()
                .enumerate()
                .map(|(i, word)| if i == 0 { word.to_lowercase() } else { capitalized(word) })
                .collect(),
            Self::Pascal => words().map(capitalized).collect(),
            Self::ScreamingSnake => words().map(str::to_uppercase).collect::<Vec<_>>().join("_"),
            Self::Kebab => words().map(str::to_lowercase).collect::<Vec<_>>().join("-"),
        }
    }
}

fn container_rename_all(input: &DeriveInput) -> Result<Option<RenameAll>> {
    let mut rule = None;
    for attr in input.attrs.iter().filter(|attr| attr.path().is_ident("kiseri")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename_all") {
                rule = Some(RenameAll::parse(&meta.value()?.parse()?)?);
                Ok(())
            } else {
                Err(meta.error("unknown `kiseri` container attribute; expected `rename_all = \"...\"`"))
            }
        })?;
    }
    Ok(rule)
}

/// The tokens that read one field: a `Result<Ty>` expression, wrapped for `default`.
fn field_read(field: &Field, rename_all: Option<RenameAll>) -> Result<TokenStream> {
    let name = field
        .ident
        .as_ref()
        .ok_or_else(|| Error::new_spanned(field, "FromRow needs named fields"))?;
    let ty = &field.ty;
    let (mut rename, mut default, mut read) = (None, false, Read::Plain);
    for attr in field.attrs.iter().filter(|attr| attr.path().is_ident("kiseri")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                let lit: LitStr = meta.value()?.parse()?;
                rename = Some(lit.value());
            } else if meta.path.is_ident("default") {
                default = true;
            } else if meta.path.is_ident("flatten") || meta.path.is_ident("json") || meta.path.is_ident("try_from") {
                if !matches!(read, Read::Plain) {
                    return Err(meta.error("`flatten`, `json` and `try_from` exclude each other"));
                }
                read = if meta.path.is_ident("flatten") {
                    Read::Flatten
                } else if meta.path.is_ident("json") {
                    Read::Json
                } else {
                    Read::TryFrom(Box::new(meta.value()?.parse::<LitStr>()?.parse()?))
                };
            } else {
                return Err(meta.error(
                    "unknown `kiseri` field attribute; expected `rename`, `default`, `flatten`, `try_from` or `json`",
                ));
            }
            Ok(())
        })?;
    }
    if matches!(read, Read::Flatten) && rename.is_some() {
        return Err(Error::new_spanned(
            field,
            "`flatten` reads no column, so `rename` has no effect",
        ));
    }

    let name = name.to_string();
    let name = name.trim_start_matches("r#");
    let column = rename.unwrap_or_else(|| rename_all.map_or_else(|| name.to_owned(), |rule| rule.apply(name)));
    let decode_error = quote! {
        |message: ::std::string::String| ::kiseri::Error::Decode { column: #column.to_owned(), message }
    };
    let result = match read {
        Read::Plain => quote! { ::kiseri::Row::get::<#ty>(row, #column) },
        Read::Flatten => quote! { <#ty as ::kiseri::FromRow>::from_row(row) },
        Read::TryFrom(source) => quote! {
            ::kiseri::Row::get::<#source>(row, #column).and_then(|value| {
                <#ty as ::core::convert::TryFrom<#source>>::try_from(value)
                    .map_err(|error| (#decode_error)(::std::string::ToString::to_string(&error)))
            })
        },
        // A SQL NULL reads as JSON null, so `Option<T>` fields get `None` and others get an error.
        // The message names the target type, not the text, so a decode error never echoes the data.
        Read::Json => quote! {
            ::kiseri::Row::get::<::core::option::Option<::kiseri::__private::serde_json::Value>>(row, #column)
                .and_then(|value| {
                    ::kiseri::__private::serde_json::from_value::<#ty>(value.unwrap_or_default()).map_err(|_| {
                        (#decode_error)(::std::format!("the JSON does not match {}", ::core::stringify!(#ty)))
                    })
                })
        },
    };
    let value = if default {
        quote! {
            match #result {
                ::core::result::Result::Ok(value) => value,
                ::core::result::Result::Err(::kiseri::Error::ColumnNotFound { .. }) => ::core::default::Default::default(),
                ::core::result::Result::Err(error) => return ::core::result::Result::Err(error),
            }
        }
    } else {
        quote! { #result? }
    };
    let ident = &field.ident;
    Ok(quote! { #ident: #value })
}

pub(crate) fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => &fields.named,
            _ => return Err(Error::new_spanned(&input.ident, "FromRow needs a struct with named fields")),
        },
        _ => return Err(Error::new_spanned(&input.ident, "FromRow can only be derived for a struct")),
    };
    let rename_all = container_rename_all(input)?;
    let reads = fields
        .iter()
        .map(|field| field_read(field, rename_all))
        .collect::<Result<Vec<_>>>()?;
    let name = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        impl #impl_generics ::kiseri::FromRow for #name #type_generics #where_clause {
            fn from_row(row: &::kiseri::Row) -> ::kiseri::Result<Self> {
                ::core::result::Result::Ok(Self { #(#reads),* })
            }
        }
    })
}
