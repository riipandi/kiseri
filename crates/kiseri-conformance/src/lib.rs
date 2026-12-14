//! The behavior suite every kiseri driver runs.
//!
//! A case is an `async fn` over a [`Fixture`]: a `Kiseri` on a fresh database holding the shared
//! [`seed`], and the [`Profile`] of the driver under test. A driver crate implements [`Harness`] in
//! its tests and calls [`conformance_tests!`], which turns each case into one `#[test]`. Where drivers
//! differ on purpose, the difference is a field of [`Profile`] that the case asserts, never a skipped
//! test.

pub mod cases;
pub mod seed;

mod harness;

pub use harness::{Fixture, Harness, Profile};

/// Generates one `#[test]` per case, inside a `conformance` module, for a [`Harness`] type.
///
/// Attributes after the type (`#[ignore = "needs DATABASE_URL"]`) go on every generated test.
#[macro_export]
macro_rules! conformance_tests {
    ($harness:ty $(, #[$attr:meta])* $(,)?) => {
        $crate::conformance_tests!(
            @each $harness, [$(#[$attr])*],
            select_joins_filters_orders_and_limits,
            select_orders_descending_and_pages,
            select_groups_having_distinct_and_in_lists,
            a_null_condition_matches_null_rows,
            take_first_variants,
            insert_reports_its_counts,
            insert_with_returning_returns_rows,
            update_and_delete_report_their_counts,
            update_and_delete_with_returning_return_rows,
        );
    };
    (@each $harness:ty, $attrs:tt, $($case:ident,)*) => {
        #[allow(missing_docs)]
        mod conformance {
            use super::*;
            $($crate::conformance_tests!(@one $harness, $attrs, $case);)*
        }
    };
    // One test per call: a repetition cannot expand `$attrs` inside the per-case repetition.
    (@one $harness:ty, [$($attr:tt)*], $case:ident) => {
        #[test]
        $($attr)*
        fn $case() {
            <$harness as $crate::Harness>::block_on(async {
                let fixture = <$harness as $crate::Harness>::seeded().await;
                $crate::cases::$case(&fixture).await;
            });
        }
    };
}
