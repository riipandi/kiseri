//! Mirrors Kysely's `RootOperationNode` in `query-compiler/query-compiler.ts`.

use super::{
    AlterTableNode, CreateIndexNode, CreateTableNode, DeleteQueryNode, DropIndexNode, DropTableNode, InsertQueryNode,
    MergeQueryNode, RawNode, SelectQueryNode, UpdateQueryNode,
};

/// The top node of a query, what the compiler turns into SQL.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub enum RootNode {
    /// A `select` query.
    Select(Box<SelectQueryNode>),
    /// An `insert` query.
    Insert(Box<InsertQueryNode>),
    /// An `update` query.
    Update(Box<UpdateQueryNode>),
    /// A `delete` query.
    Delete(Box<DeleteQueryNode>),
    /// A `merge` query.
    Merge(Box<MergeQueryNode>),
    /// Raw SQL.
    Raw(RawNode),
    /// A `create table` statement.
    CreateTable(Box<CreateTableNode>),
    /// An `alter table` statement.
    AlterTable(Box<AlterTableNode>),
    /// A `drop table` statement.
    DropTable(Box<DropTableNode>),
    /// A `create index` statement.
    CreateIndex(Box<CreateIndexNode>),
    /// A `drop index` statement.
    DropIndex(Box<DropIndexNode>),
}
