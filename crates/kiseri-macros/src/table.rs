//! Expansion of `#[derive(Table)]`.

use std::collections::HashSet;

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, LitStr, Result};

use crate::from_row::{Read, container_attrs, field_spec, impl_from_row};

/// `WizardHouse` is `wizard_house` and `HTTPServer` is `http_server`; the name is not pluralized.
fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_uppercase() {
            let after_lower = i > 0 && (chars[i - 1].is_lowercase() || chars[i - 1].is_ascii_digit());
            let acronym_end =
                i > 0 && chars[i - 1].is_uppercase() && chars.get(i + 1).is_some_and(|next| next.is_lowercase());
            if after_lower || acronym_end {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn non_empty(lit: &LitStr, what: &str) -> Result<String> {
    let value = lit.value();
    if value.is_empty() {
        return Err(Error::new_spanned(lit, format!("the {what} name is empty")));
    }
    Ok(value)
}

pub(crate) fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => &fields.named,
            _ => return Err(Error::new_spanned(&input.ident, "Table needs a struct with named fields")),
        },
        _ => return Err(Error::new_spanned(&input.ident, "Table can only be derived for a struct")),
    };
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "Table cannot be derived for a generic struct: a table is one type",
        ));
    }
    let container = container_attrs(input, true)?;
    let struct_name = input.ident.to_string();
    let table_name = match &container.table {
        Some(lit) => non_empty(lit, "table")?,
        None => snake_case(struct_name.trim_start_matches("r#")),
    };
    let schema = match &container.schema {
        Some(lit) => Some(non_empty(lit, "schema")?),
        None => None,
    };

    let specs = fields
        .iter()
        .map(|field| field_spec(field, container.rename_all, "Table"))
        .collect::<Result<Vec<_>>>()?;

    let name = &input.ident;
    let vis = &input.vis;
    let mut consts = Vec::new();
    let mut columns = Vec::new();
    let mut seen = HashSet::new();
    let mut const_names = HashSet::from(["TABLE".to_owned()]);
    for (field, spec) in fields.iter().zip(&specs) {
        // A flattened field reads the columns of another struct, so it has no handle of its own.
        if matches!(spec.read, Read::Flatten) {
            continue;
        }
        if !seen.insert(spec.column.clone()) {
            return Err(Error::new_spanned(
                field,
                format!("the column `{}` is named by two fields", spec.column),
            ));
        }
        let ident = spec.ident.to_string();
        let const_name = ident.trim_start_matches("r#").to_uppercase();
        if !const_names.insert(const_name.clone()) {
            return Err(Error::new_spanned(
                field,
                if const_name == "TABLE" {
                    "a field named `table` would make a handle named `TABLE`, which is the handle of the table; \
                     rename the field and keep the column with `#[kiseri(rename = \"table\")]`"
                        .to_owned()
                } else {
                    format!("two fields would make the handle `{const_name}`")
                },
            ));
        }
        // A `try_from` field is stored as its source type, and that is what the column compares with.
        let value_type = match &spec.read {
            Read::TryFrom(source) => quote! { #source },
            _ => {
                let ty = spec.ty;
                quote! { #ty }
            }
        };
        let const_ident = syn::Ident::new(&const_name, spec.ident.span());
        let column = &spec.column;
        let doc = format!("The handle of the column `{column}`.");
        consts.push(quote! {
            #[doc = #doc]
            #vis const #const_ident: ::kiseri::table::Column<#name, #value_type> = ::kiseri::table::Column::new(#column);
        });
        columns.push(column.clone());
    }

    let schema_fn = schema.map(|schema| {
        quote! {
            fn schema_name() -> ::core::option::Option<&'static str> {
                ::core::option::Option::Some(#schema)
            }
        }
    });
    let table_doc = format!("The handle of the table `{table_name}`.");
    let from_row = impl_from_row(input, &specs);
    Ok(quote! {
        #[allow(dead_code)]
        impl #name {
            #[doc = #table_doc]
            #vis const TABLE: ::kiseri::table::TableRef<#name> = ::kiseri::table::TableRef::new();
            #(#consts)*
        }

        impl ::kiseri::table::Table for #name {
            fn table_name() -> &'static str {
                #table_name
            }

            #schema_fn

            fn column_names() -> &'static [&'static str] {
                &[#(#columns),*]
            }
        }

        #from_row
    })
}

#[cfg(test)]
mod tests {
    use super::snake_case;

    #[test]
    fn struct_names_become_snake_case() {
        for (input, expected) in [
            ("Wizard", "wizard"),
            ("WizardHouse", "wizard_house"),
            ("HTTPServer", "http_server"),
            ("Owl2Wand", "owl2_wand"),
            ("house", "house"),
        ] {
            assert_eq!(snake_case(input), expected, "input {input:?}");
        }
    }
}
