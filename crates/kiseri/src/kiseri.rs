//! Mirrors Kysely's `kysely.ts`; the schema builders are `QueryCreator::schema` and the
//! transaction methods are in `transaction.rs`.

use std::ops::Deref;
use std::sync::Arc;

use crate::dialect::Dialect;
use crate::plugin::{Plugin, WithSchema};
use crate::query_builder::QueryContext;
use crate::query_creator::QueryCreator;

/// The entry point: one instance per database, cheap to clone and shared across threads.
///
/// Kysely's `Kysely` extends `QueryCreator`; `Kiseri` dereferences to it, so
/// `db.select_from("wizard")` reads the same and the query-starting methods live in one place.
///
/// ```
/// use kiseri::Kiseri;
/// use kiseri_postgres::PostgresDialect;
/// use kiseri_sqlite::SqliteDialect;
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
/// use kiseri_postgres::PostgresDialect;
///
/// let db = Kiseri::new(PostgresDialect::compile_only());
///
/// let query = db
///     .select_from("wizard as w")
///     .inner_join("house as h", "h.id", "w.house_id")
///     .select(["w.first_name", "h.name as house"])
///     .and_where("h.name", "=", "Gryffindor")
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
            plugins: Arc::from(Vec::new()),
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

    /// Returns an instance that also runs `plugin`, after the plugins this one has. The instance
    /// this is called on is unchanged. A [`Plugin`] rewrites each query before it compiles, and
    /// its result after it runs; see the [`plugin`](crate::plugin) module for the four that ship.
    ///
    /// ```
    /// use kiseri::Kiseri;
    /// use kiseri::plugin::CamelCase;
    /// use kiseri_sqlite::SqliteDialect;
    ///
    /// let db = Kiseri::new(SqliteDialect::compile_only());
    /// let camel = db.with_plugin(CamelCase::new());
    ///
    /// assert_eq!(db.select_from("spellBook").select_all().compile()?.sql, r#"select * from "spellBook""#);
    /// assert_eq!(camel.select_from("spellBook").select_all().compile()?.sql, r#"select * from "spell_book""#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn with_plugin(&self, plugin: impl Plugin + 'static) -> Self {
        let mut plugins = self.context.plugins.to_vec();
        plugins.push(Arc::new(plugin));
        self.with_plugins(plugins)
    }

    /// Returns an instance that qualifies every table with `schema`, running the
    /// [`WithSchema`] plugin before the plugins this one has. The instance this is called on is
    /// unchanged.
    ///
    /// ```
    /// use kiseri::Kiseri;
    /// use kiseri_postgres::PostgresDialect;
    ///
    /// let db = Kiseri::new(PostgresDialect::compile_only()).with_schema("hogwarts");
    /// let query = db.select_from("wizard").select_all().compile()?;
    /// assert_eq!(query.sql, r#"select * from "hogwarts"."wizard""#);
    /// # Ok::<(), kiseri::Error>(())
    /// ```
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn with_schema(&self, schema: &str) -> Self {
        let mut plugins: Vec<Arc<dyn Plugin>> = vec![Arc::new(WithSchema::new(schema))];
        plugins.extend(self.context.plugins.iter().cloned());
        self.with_plugins(plugins)
    }

    /// Returns an instance with no plugin. The instance this is called on is unchanged.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn without_plugins(&self) -> Self {
        self.with_plugins(Vec::new())
    }

    fn with_plugins(&self, plugins: Vec<Arc<dyn Plugin>>) -> Self {
        let mut next = self.clone();
        next.context.plugins = Arc::from(plugins);
        next.creator = QueryCreator::new(next.context.clone());
        next
    }
}

impl Deref for Kiseri {
    type Target = QueryCreator;

    fn deref(&self) -> &QueryCreator {
        &self.creator
    }
}
