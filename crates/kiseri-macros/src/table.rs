//! Expansion of `#[derive(Table)]`.

use std::collections::HashSet;

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, LitStr, Result};

use crate::from_row::{FieldSpec, Read, container_attrs, field_spec, impl_from_row};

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

    let (new_struct, patch_struct) = insert_and_update_structs(input, &specs);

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

        #new_struct

        #patch_struct
    })
}

/// `NewWizard`, the row of an insert, and `WizardPatch`, the assignments of an update, with their
/// `IntoRows`, `IntoRow`, and `IntoAssignments` impls.
///
/// A field holds the type its column holds: the source type of a `try_from` field, and a
/// `serde_json::Value` for a `json` field, which the caller serializes because a conversion that can
/// fail does not fit `IntoRows`. A flattened field reads another struct's columns and has none.
fn insert_and_update_structs(input: &DeriveInput, specs: &[FieldSpec<'_>]) -> (TokenStream, TokenStream) {
    let vis = &input.vis;
    let name = input.ident.to_string();
    let name = name.trim_start_matches("r#");
    let new_name = syn::Ident::new(&format!("New{name}"), input.ident.span());
    let patch_name = syn::Ident::new(&format!("{name}Patch"), input.ident.span());

    let (mut new_fields, mut new_pushes) = (Vec::new(), Vec::new());
    let (mut patch_fields, mut patch_pushes) = (Vec::new(), Vec::new());
    for spec in specs.iter().filter(|spec| !matches!(spec.read, Read::Flatten)) {
        let ident = &spec.ident;
        let column = &spec.column;
        let (column_type, into_value) = match &spec.read {
            Read::TryFrom(source) => (quote! { #source }, quote! { ::kiseri::Value::from(value) }),
            Read::Json => (
                quote! { ::kiseri::__private::serde_json::Value },
                quote! { ::kiseri::Value::Json(value) },
            ),
            _ => {
                let ty = spec.ty;
                (quote! { #ty }, quote! { ::kiseri::Value::from(value) })
            }
        };
        if !spec.generated {
            let doc = format!("The value of the column `{column}`.");
            if spec.db_default {
                let doc = format!("{doc} `None` leaves it to the column's default.");
                new_fields.push(quote! { #[doc = #doc] #vis #ident: ::core::option::Option<#column_type> });
                new_pushes.push(quote! {
                    if let ::core::option::Option::Some(value) = self.#ident {
                        row.push((::std::string::String::from(#column), #into_value));
                    }
                });
            } else {
                new_fields.push(quote! { #[doc = #doc] #vis #ident: #column_type });
                new_pushes.push(quote! {
                    {
                        let value = self.#ident;
                        row.push((::std::string::String::from(#column), #into_value));
                    }
                });
            }
        }
        if !spec.generated || spec.updatable {
            let doc = format!("The new value of the column `{column}`; `None` leaves it as it is.");
            patch_fields.push(quote! { #[doc = #doc] #vis #ident: ::core::option::Option<#column_type> });
            patch_pushes.push(quote! {
                if let ::core::option::Option::Some(value) = self.#ident {
                    assignments.push((::std::string::String::from(#column), #into_value));
                }
            });
        }
    }

    let new_doc = format!("A row to insert into `{name}`'s table: pass one, or a `Vec` of them, to `values`.");
    let patch_doc = format!("The columns to change in `{name}`'s table: pass it to `set_from`.");
    let new_struct = quote! {
        #[doc = #new_doc]
        #[allow(dead_code)]
        #[derive(::core::fmt::Debug, ::core::clone::Clone, ::core::cmp::PartialEq)]
        #vis struct #new_name {
            #(#new_fields,)*
        }

        impl ::kiseri::IntoRow for #new_name {
            #[allow(unused_mut)]
            fn into_row(self) -> ::std::vec::Vec<(::std::string::String, ::kiseri::Value)> {
                let mut row = ::std::vec::Vec::new();
                #(#new_pushes)*
                row
            }
        }

        impl ::kiseri::IntoRows for #new_name {
            fn into_rows(self) -> ::std::vec::Vec<::std::vec::Vec<(::std::string::String, ::kiseri::Value)>> {
                ::std::vec![::kiseri::IntoRow::into_row(self)]
            }
        }
    };
    let patch_struct = quote! {
        #[doc = #patch_doc]
        #[allow(dead_code)]
        #[derive(::core::fmt::Debug, ::core::clone::Clone, ::core::cmp::PartialEq, ::core::default::Default)]
        #vis struct #patch_name {
            #(#patch_fields,)*
        }

        impl ::kiseri::IntoAssignments for #patch_name {
            #[allow(unused_mut)]
            fn into_assignments(self) -> ::std::vec::Vec<(::std::string::String, ::kiseri::Value)> {
                let mut assignments = ::std::vec::Vec::new();
                #(#patch_pushes)*
                assignments
            }
        }
    };
    (new_struct, patch_struct)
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
