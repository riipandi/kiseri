//! A connection plus the means to run a statement the schema builders do not cover (`create
//! database`, `drop view`, a `pragma`), with every name quoted by the dialect's compiler.

use std::sync::Arc;

use kiseri::dialect::Dialect;
use kiseri::driver::TransactionSettings;
use kiseri::driver::{Driver, QueryResult};
use kiseri::operation_node::{
    ExpressionNode, IdentifierNode, RawNode, RootNode, SchemableIdentifierNode, TableNode, ValueNode,
};
use kiseri::sql::AssertSqlSafe;
use kiseri::{Kiseri, QueryCompiler, QueryId};

use crate::error::CliError;

/// Which database a [`Session`] talks to, for the few statements that differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Engine {
    // A build without a driver feature constructs neither.
    #[cfg_attr(not(feature = "postgres"), allow(dead_code))]
    Postgres,
    #[cfg_attr(not(feature = "sqlite"), allow(dead_code))]
    Sqlite,
}

/// An open database: the `Kiseri` the migrator uses, and a way to run one-off DDL on the same driver.
pub(crate) struct Session {
    pub(crate) db: Kiseri,
    pub(crate) engine: Engine,
    driver: Arc<dyn Driver>,
    compiler: Arc<dyn QueryCompiler>,
}

impl Session {
    #[cfg_attr(not(any(feature = "postgres", feature = "sqlite")), allow(dead_code))]
    pub(crate) fn new(dialect: impl Dialect + 'static, engine: Engine) -> Self {
        let driver = dialect.create_driver();
        let compiler = dialect.create_query_compiler();
        Self {
            db: Kiseri::new(dialect),
            engine,
            driver,
            compiler,
        }
    }

    /// Compiles and runs `statement`. The connection goes back to the driver whether or not the
    /// statement succeeds.
    pub(crate) async fn run(&self, statement: &RootNode) -> Result<QueryResult, CliError> {
        let query = self.compiler.compile_query(statement, QueryId::new())?;
        let mut connection = self.driver.acquire_connection().await?;
        let result = connection.execute_query(&query).await;
        self.driver.release_connection(connection).await?;
        Ok(result?)
    }

    /// Runs `statements` in order inside one transaction: all of them take effect, or the first
    /// failure rolls every one back and is returned. Every statement is compiled before the
    /// transaction starts, so a statement that cannot compile changes nothing.
    pub(crate) async fn run_in_transaction(&self, statements: &[RootNode]) -> Result<(), CliError> {
        let queries = statements
            .iter()
            .map(|statement| self.compiler.compile_query(statement, QueryId::new()))
            .collect::<Result<Vec<_>, _>>()?;
        let mut connection = self.driver.acquire_connection().await?;
        let outcome = async {
            connection.begin_transaction(TransactionSettings::default()).await?;
            for query in &queries {
                if let Err(error) = connection.execute_query(query).await {
                    // The statement's own error is the one worth reporting; a rollback that
                    // fails too leaves the connection to be dropped by the release below.
                    let _ = connection.rollback_transaction().await;
                    return Err(error);
                }
            }
            connection.commit_transaction().await
        }
        .await;
        self.driver.release_connection(connection).await?;
        Ok(outcome?)
    }
}

/// Fixed SQL followed by the names and words after it, so a name is always quoted and the text
/// is always a literal of this crate.
pub(crate) fn statement(sql: &'static str, parts: Vec<ExpressionNode>) -> RootNode {
    RootNode::Raw(RawNode::new(sql, parts))
}

/// SQL text from a file or the command line of the user, which goes to the database as written
/// because it is theirs and nothing else is spliced into it.
pub(crate) fn user_sql(text: &str) -> RootNode {
    RootNode::Raw(RawNode::new(AssertSqlSafe(text.to_owned()), Vec::new()))
}

/// A quoted name, such as the database in `create database <name>`.
pub(crate) fn identifier(name: &str) -> ExpressionNode {
    ExpressionNode::Identifier(IdentifierNode { name: name.to_owned() })
}

/// A text value the compiler binds as a parameter, never writes into the SQL.
pub(crate) fn text(value: &str) -> ExpressionNode {
    ExpressionNode::Value(ValueNode {
        value: kiseri::Value::Text(value.to_owned()),
        immediate: false,
    })
}

/// A quoted table or view name, with its schema when it has one.
pub(crate) fn table(schema: Option<&str>, name: &str) -> ExpressionNode {
    ExpressionNode::Table(TableNode {
        table: SchemableIdentifierNode {
            schema: schema.map(|schema| IdentifierNode {
                name: schema.to_owned(),
            }),
            identifier: IdentifierNode { name: name.to_owned() },
        },
    })
}

/// A fixed word after a name, such as ` cascade`.
pub(crate) fn word(text: &'static str) -> ExpressionNode {
    ExpressionNode::Raw(RawNode::new(text, Vec::new()))
}

// The compilers are in the driver crates, which the CLI links only with their features.
#[cfg(all(test, any(feature = "postgres", feature = "sqlite")))]
mod tests {
    use super::*;

    fn sql(dialect: impl Dialect, root: &RootNode) -> String {
        dialect
            .create_query_compiler()
            .compile_query(root, QueryId::new())
            .unwrap()
            .sql
    }

    #[test]
    fn names_are_quoted_and_doubled() {
        #[cfg(feature = "postgres")]
        {
            let create = statement("create database ", vec![identifier("hogwarts\"; drop table wizard; --")]);
            assert_eq!(
                sql(kiseri_postgres::PostgresDialect::compile_only(), &create),
                r#"create database "hogwarts""; drop table wizard; --""#
            );
        }
        #[cfg(feature = "sqlite")]
        {
            let drop = statement(
                "drop view if exists ",
                vec![table(Some("great hall"), "house"), word(" cascade")],
            );
            assert_eq!(
                sql(kiseri_sqlite::SqliteDialect::compile_only(), &drop),
                r#"drop view if exists "great hall"."house" cascade"#
            );
        }
    }
}
