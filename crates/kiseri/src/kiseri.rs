//! Mirrors Kysely's `kysely.ts`, without plugins; the schema builders are `QueryCreator::schema`
//! and the transaction methods are in `transaction.rs`.

use std::ops::Deref;

use crate::dialect::Dialect;
use crate::query_builder::QueryContext;
use crate::query_creator::QueryCreator;

/// The entry point: one instance per database, cheap to clone and shared across threads.
///
/// Kysely's `Kysely` extends `QueryCreator`; `Kiseri` dereferences to it, so
/// `db.select_from("wizard")` reads the same and the query-starting methods live in one place.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::dialect::postgres::PostgresDialect;
/// use kiseri::dialect::sqlite::SqliteDialect;
///
/// let postgres = Kiseri::new(PostgresDialect::compile_only());
/// let sqlite = Kiseri::new(SqliteDialect::compile_only());
///
/// let query = postgres.select_from("wizard").select_all().compile()?;
/// assert_eq!(query.sql, r#"select * from "wizard""#);
///
/// let query = sqlite.select_from("wizard").select_all().compile()?;
/// assert_eq!(query.sql, r#"select * from "wizard""#);
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// A query with a join, a condition, and an order:
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri::dialect::postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
///
/// let query = db
///     .select_from("wizard as w")
///     .inner_join("house as h", "h.id", "w.house_id")
///     .select(["w.first_name", "h.name as house"])
///     .where_("h.name", "=", "Gryffindor")
///     .order_by("w.first_name")
///     .compile()?;
///
/// println!("{}", query.sql);
/// println!("{:?}", query.parameters);
/// assert_eq!(
///     query.sql,
///     concat!(
///         r#"select "w"."first_name", "h"."name" as "house" from "wizard" as "w" "#,
///         r#"inner join "house" as "h" on "h"."id" = "w"."house_id" "#,
///         r#"where "h"."name" = $1 order by "w"."first_name""#,
///     )
/// );
/// assert_eq!(query.parameters, [kiseri::Value::from("Gryffindor")]);
/// # Ok::<(), kiseri::Error>(())
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct Kiseri {
    creator: QueryCreator,
    pub(crate) context: QueryContext,
}

impl Kiseri {
    /// Creates an instance that compiles queries for `dialect`.
    ///
    /// Since v0.1.0.
    pub fn new(dialect: impl Dialect + 'static) -> Self {
        let context = QueryContext {
            compiler: dialect.create_query_compiler(),
            adapter: dialect.create_adapter(),
            driver: dialect.create_driver(),
            introspector: dialect.create_introspector(),
            cancel_strategy: dialect.default_cancel_strategy(),
            pinned: None,
            #[cfg(feature = "tracing")]
            log_parameters: false,
        };
        Self {
            creator: QueryCreator::new(context.clone()),
            context,
        }
    }

    /// Includes the bound parameters in the query event of the `tracing` feature; they are left
    /// out by default because they can carry personal data. Set it before starting transactions
    /// or queries: they take the setting that is current when they start.
    ///
    /// Kysely takes a `log` callback instead; this is the one switch the events need.
    ///
    /// Since v0.1.0.
    #[cfg(feature = "tracing")]
    #[must_use]
    pub fn log_parameters(mut self, enabled: bool) -> Self {
        self.context.log_parameters = enabled;
        self.creator = QueryCreator::new(self.context.clone());
        self
    }
}

impl Deref for Kiseri {
    type Target = QueryCreator;

    fn deref(&self) -> &QueryCreator {
        &self.creator
    }
}

#[cfg(test)]
mod tests {
    use super::Kiseri;
    use crate::dialect::postgres::PostgresDialect;
    use crate::dialect::sqlite::SqliteDialect;
    use crate::query_builder::{DeleteQueryBuilder, InsertQueryBuilder, SelectQueryBuilder, UpdateQueryBuilder};
    use crate::{Error, Result};

    fn both() -> [Kiseri; 2] {
        [
            Kiseri::new(PostgresDialect::compile_only()),
            Kiseri::new(SqliteDialect::compile_only()),
        ]
    }

    #[test]
    fn handles_cross_threads() {
        fn send_sync<T: Send + Sync>() {}
        fn clone<T: Clone>() {}
        send_sync::<Kiseri>();
        send_sync::<SelectQueryBuilder>();
        send_sync::<InsertQueryBuilder>();
        send_sync::<UpdateQueryBuilder>();
        send_sync::<DeleteQueryBuilder>();
        clone::<Kiseri>();
    }

    #[test]
    fn delete_from_compiles() -> Result<()> {
        for db in both() {
            assert_eq!(db.delete_from("wizard").compile()?.sql, r#"delete from "wizard""#);
        }
        Ok(())
    }

    #[test]
    fn select_from_with_schema_and_alias() -> Result<()> {
        for db in both() {
            let sql = db.select_from("hogwarts.wizard as w").select_all().compile()?.sql;
            assert_eq!(sql, r#"select * from "hogwarts"."wizard" as "w""#);
        }
        Ok(())
    }

    #[test]
    fn select_without_selection_is_an_error() {
        for db in both() {
            assert!(matches!(
                db.select_from("wizard").compile(),
                Err(Error::EmptySelection { table }) if table == "wizard"
            ));
        }
    }

    #[test]
    fn empty_insert_and_update_are_errors() {
        for db in both() {
            assert!(matches!(
                db.insert_into("wizard").compile(),
                Err(Error::EmptyInsert { table }) if table == "wizard"
            ));
            assert!(matches!(
                db.update_table("wizard").compile(),
                Err(Error::EmptyUpdate { table }) if table == "wizard"
            ));
        }
    }

    #[test]
    fn a_parse_error_is_returned_by_compile() {
        let invalid =
            |result: Result<_>| matches!(result, Err(Error::InvalidReference { reference }) if reference == "a.b.c");
        for db in both() {
            assert!(invalid(db.select_from("a.b.c").select_all().compile()));
            assert!(invalid(db.insert_into("a.b.c").compile()));
            assert!(invalid(db.update_table("a.b.c").compile()));
            assert!(invalid(db.delete_from("a.b.c").compile()));
        }
    }

    #[test]
    fn a_clone_compiles_the_same_query() -> Result<()> {
        let db = Kiseri::new(PostgresDialect::compile_only());
        let query = db.select_from("spell").select_all();
        assert_eq!(query.clone().compile()?.sql, query.compile()?.sql);
        assert_eq!(db.clone().delete_from("spell").compile()?.sql, r#"delete from "spell""#);
        Ok(())
    }
}
