//! Conditions and values built inside a query, as in Kysely's `expression/` folder.
//!
//! Since v0.1.0.

// Kept as `expression.rs` to mirror Kysely's file layout.
#[allow(clippy::module_inception)]
mod expression;
mod expression_builder;

pub use expression::Expression;
pub use expression_builder::ExpressionBuilder;
