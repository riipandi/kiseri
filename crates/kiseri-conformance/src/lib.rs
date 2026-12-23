//! The behavior suite every Kiseri driver runs.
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

/// Generates one `#[test]` per case, inside a `conformance` module, for a [`Harness`] type. The cases
/// that run a `Migrator` are in `conformance::migrations`.
///
/// Attributes after the type (`#[ignore = "needs DATABASE_URL"]`) go on every generated test.
#[macro_export]
macro_rules! conformance_tests {
    ($harness:ty $(, #[$attr:meta])* $(,)?) => {
        $crate::conformance_tests!(
            @each $harness, [$(#[$attr])*],
            [
                select_joins_filters_orders_and_limits,
                select_orders_descending_and_pages,
                aliased_subqueries_work_in_the_select_list_and_as_tables,
                cast_between_and_parentheses_run,
                an_outer_join_takes_two_conditions,
                update_from_reads_another_table,
                explain_returns_the_plan_and_runs_nothing,
                explain_takes_the_format_and_options_the_database_has,
                modify_end_adds_sql_to_the_end_of_the_statement,
                multi_table_updates_and_deletes_follow_the_profile,
                aggregates_group_filter_and_count_rows,
                window_functions_number_rows_per_partition,
                case_expressions_choose_a_value_per_row,
                recursive_and_materialized_ctes_run,
                set_operations_combine_ordered_and_limited_queries,
                insert_from_a_select_copies_rows,
                upserts_insert_update_or_skip,
                plugins_rewrite_queries_and_rows,
                select_groups_having_distinct_and_in_lists,
                a_null_condition_matches_null_rows,
                take_first_variants,
                insert_reports_its_counts,
                insert_with_returning_returns_rows,
                update_and_delete_report_their_counts,
                update_and_delete_with_returning_return_rows,
                core_values_round_trip,
                nulls_and_text_decode_to_values,
                text_with_quotes_and_unicode_is_bound,
                execute_as_decodes_into_a_derived_struct,
                a_raw_statement_creates_a_view_that_reads_back,
                typed_handles_select_filter_and_decode,
                typed_inserts_and_updates_through_the_structs,
                decode_errors_name_the_column,
                a_syntax_error_is_a_database_error,
                a_missing_table_is_a_database_error,
                a_unique_violation_maps_to_its_kind,
                a_primary_key_violation_maps_to_the_unique_kind,
                a_foreign_key_violation_maps_to_its_kind,
                a_not_null_violation_maps_to_its_kind,
                a_check_violation_maps_to_its_kind,
                a_second_statement_in_one_query_is_rejected,
                a_transaction_commits_on_ok_and_returns_the_value,
                a_transaction_rolls_back_on_err_and_returns_the_error,
                a_user_error_rolls_back_too,
                nested_savepoints_roll_back_to_the_right_point,
                a_failed_statement_can_be_undone_with_a_savepoint,
                a_savepoint_name_cannot_carry_sql,
                transaction_settings_follow_the_profile,
                a_closure_transaction_follows_the_settings_profile,
                a_dropped_uncommitted_transaction_is_rolled_back,
                a_dropped_transaction_future_is_rolled_back,
                a_committed_transaction_refuses_more_use,
                a_rolled_back_transaction_refuses_more_use,
                a_failed_statement_aborts_the_transaction_where_the_database_says_so,
                a_closure_that_swallows_an_error_commits_only_where_the_transaction_survives,
                the_outer_db_inside_a_transaction_follows_the_connection_model,
                a_connection_block_pins_one_connection,
                stream_yields_every_row_one_at_a_time,
                stream_as_decodes_into_a_struct,
                a_decode_error_ends_the_stream_and_frees_its_connection,
                a_decode_error_leaves_the_transaction_usable,
                ten_thousand_rows_arrive_in_bounded_chunks,
                an_empty_result_ends_without_a_chunk,
                a_chunk_size_of_zero_streams_one_row_at_a_time,
                a_failing_statement_ends_the_stream_with_its_error,
                a_stream_that_ends_on_an_error_frees_its_connection_at_the_end,
                a_stream_that_ends_on_an_error_does_not_hold_up_its_transaction,
                a_statement_without_rows_streams_its_counts,
                a_write_streamed_inside_a_transaction_reports_its_count,
                a_write_with_returning_keeps_its_changes_when_streamed,
                a_stream_inside_a_transaction_sees_its_rows_and_leaves_it_open,
                a_dropped_stream_frees_the_connection,
                a_dropped_chunk_stream_leaves_its_connection_usable,
                a_dropped_long_query_is_interrupted,
                a_dropped_long_stream_is_interrupted,
                a_dropped_stream_logs_one_cancelled_event_with_the_rows_read,
                a_stream_read_to_its_end_logs_one_ok_event,
                a_failing_stream_logs_one_error_event,
                ignore_query_lets_the_statement_finish,
                create_table_runs_with_columns_defaults_and_constraints,
                a_text_default_with_a_quote_and_a_backslash_round_trips,
                create_table_as_and_drop_table_run,
                alter_table_runs_the_forms_every_driver_supports,
                indexes_run_and_enforce_uniqueness,
                ddl_runs_inside_a_transaction_and_rolls_back_with_it,
                introspection_lists_tables_views_and_columns,
                the_migration_table_is_left_out_unless_asked,
                a_renamed_migration_table_is_left_out_instead,
                introspection_reads_through_a_transaction_and_sees_its_ddl,
                sql_and_rust_seeds_commit_their_rows,
                a_failing_seed_rolls_back_all_of_its_changes,
            ]
            // Every case here runs a `Migrator`. They sit in a module of their own, so a suite whose
            // connections cannot hold the migration lock leaves them out with one filter.
            [
                the_migration_table_has_the_recorded_columns,
                migrate_to_latest_runs_every_pending_migration_in_one_batch,
                a_later_run_is_the_next_batch,
                migrate_up_applies_the_next_migration_as_its_own_batch,
                rollback_batch_undoes_exactly_the_last_batch,
                migrate_down_undoes_the_last_steps_across_batches,
                migrate_to_goes_up_and_down_and_keeps_the_target,
                reset_undoes_every_migration,
                a_failing_migration_leaves_no_row_and_no_ddl,
                no_transaction_keeps_the_statements_that_ran_before_a_failure,
                a_down_that_fails_keeps_the_row_and_the_ddl,
                a_rollback_that_reaches_a_migration_without_down_fails_before_anything_runs,
                a_changed_file_fails_unless_the_checksum_is_ignored,
                a_migration_below_the_latest_applied_one_fails_unless_unordered_is_allowed,
                an_applied_migration_without_a_file_fails,
                duplicate_versions_fail_before_the_database_is_touched,
                a_migration_that_did_not_parse_fails_the_run,
                status_lists_applied_pending_changed_and_missing,
                hooks_fire_in_order_around_each_migration,
                rust_migrations_run_up_and_down_on_the_migrators_connection,
                a_rust_migration_rolls_back_with_its_transaction_and_runs_outside_one_when_asked,
                a_rust_migration_without_down_is_irreversible,
                the_migration_table_name_is_configurable,
                migrations_read_from_a_folder_run,
                two_migrators_at_once_apply_each_migration_once,
            ]
            // The value types run when the driver crate enables the feature that binds them.
            ["json": [json_round_trips]]
            ["uuid": [uuid_round_trips]]
            ["jiff": [dates_and_timestamps_round_trip]]
        );
    };
    (
        @each $harness:ty, $attrs:tt,
        [$($case:ident,)*]
        [$($migration:ident,)*]
        $([$feature:literal : [$($gated:ident),*]])*
    ) => {
        #[allow(missing_docs)]
        mod conformance {
            use super::*;
            $($crate::conformance_tests!(@one $harness, $attrs, [], $case);)*
            $($($crate::conformance_tests!(@one $harness, $attrs, [#[cfg(feature = $feature)]], $gated);)*)*

            mod migrations {
                use super::*;
                $($crate::conformance_tests!(@one $harness, $attrs, [], $migration);)*
            }
        }
    };
    // One test per call: a repetition cannot expand `$attrs` inside the per-case repetition.
    (@one $harness:ty, [$($attr:tt)*], [$($gate:tt)*], $case:ident) => {
        $($gate)*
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
