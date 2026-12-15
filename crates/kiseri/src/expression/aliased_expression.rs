//! Mirrors Kysely's `expression/expression.ts` `AliasedExpression`.

use crate::operation_node::{AliasNode, ExpressionNode};
use crate::parser::identifier;
use crate::{Error, Result};

/// An [`Expression`](super::Expression) or a subquery with its `as` alias: what `select_expr`
/// takes in the select list, and what `select_from` and the join methods take as a table.
///
/// The alias is quoted as an identifier, never written as raw text, and an empty alias is an
/// [`Error::InvalidAlias`] that `compile()` returns, like any input mistake held by the
/// expression.
///
/// Since v0.1.0.
#[derive(Clone, Debug)]
pub struct AliasedExpression {
    node: Result<AliasNode>,
}

impl AliasedExpression {
    pub(crate) fn new(node: Result<ExpressionNode>, alias: &str) -> Self {
        let node = node.and_then(|node| {
            if alias.is_empty() {
                return Err(Error::InvalidAlias {
                    alias: alias.to_owned(),
                });
            }
            Ok(AliasNode {
                node: Box::new(node),
                alias: identifier(alias),
            })
        });
        Self { node }
    }

    pub(crate) fn into_alias_node(self) -> Result<AliasNode> {
        self.node
    }
}
