//! Turns caller input into nodes, as Kysely's `parser/` folder does.
//!
//! Each parser returns a [`Result`](crate::Result): input that Kysely would silently misread is an
//! error here, and the builders store the first one until `compile()`.

pub(crate) mod binary_operation_parser;
pub(crate) mod data_type_parser;
pub(crate) mod default_value_parser;
pub(crate) mod insert_values_parser;
pub(crate) mod join_parser;
pub(crate) mod order_by_parser;
pub(crate) mod reference_parser;
pub(crate) mod select_parser;
pub(crate) mod set_operation_parser;
pub(crate) mod table_parser;
pub(crate) mod update_set_parser;
pub(crate) mod value_parser;
pub(crate) mod with_parser;

use crate::operation_node::IdentifierNode;
use crate::{Error, Result};

pub(crate) fn identifier(name: &str) -> IdentifierNode {
    IdentifierNode { name: name.to_owned() }
}

/// Splits `name as alias` at its one ` as `, matched in any letter case, and trims both sides.
///
/// Returns the whole input trimmed when there is no alias. More than one ` as ` or an empty alias
/// is an [`Error::InvalidAlias`].
pub(crate) fn split_alias(input: &str) -> Result<(&str, Option<&str>)> {
    const SEPARATOR: &str = " as ";

    // ASCII lowercasing keeps byte offsets, so an index found in the copy slices the original.
    let lowered = input.to_ascii_lowercase();
    let mut found = lowered.match_indices(SEPARATOR).map(|(at, _)| at);
    let Some(at) = found.next() else {
        return Ok((input.trim(), None));
    };
    let alias = input[at + SEPARATOR.len()..].trim();
    if found.next().is_some() || alias.is_empty() {
        return Err(Error::InvalidAlias {
            alias: input.to_owned(),
        });
    }
    Ok((input[..at].trim(), Some(alias)))
}
