//! Typed handles for tables and columns.
//!
//! A table is a type that implements [`Table`]; its handles are constants of the types
//! [`TableRef`] and [`Column`], written once and used wherever a builder takes a string table or
//! column. A handle writes a table-qualified reference (`"wizard"."name"`, with the schema when
//! the table has one), so it is never ambiguous in a join, and a [`Column`] knows the Rust type of
//! its values: `and_where` and `set` refuse a value that does not fit it, at compile time. Strings
//! keep working everywhere, with no check, so a table under an alias is reached through strings.
//!
//! The handles build the same operation nodes the string forms do; nothing here changes the SQL a
//! query can express.
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri::table::{Column, Table, TableRef};
//! use kiseri_sqlite::SqliteDialect;
//!
//! struct Wizard;
//!
//! impl Table for Wizard {
//!     fn table_name() -> &'static str {
//!         "wizard"
//!     }
//!
//!     fn column_names() -> &'static [&'static str] {
//!         &["id", "name", "house_id"]
//!     }
//! }
//!
//! impl Wizard {
//!     const TABLE: TableRef<Wizard> = TableRef::new();
//!     const NAME: Column<Wizard, String> = Column::new("name");
//!     const HOUSE_ID: Column<Wizard, i64> = Column::new("house_id");
//! }
//!
//! let db = Kiseri::new(SqliteDialect::compile_only());
//! let query = db
//!     .select_from(Wizard::TABLE)
//!     .select(Wizard::NAME)
//!     .and_where(Wizard::HOUSE_ID, "=", 3)
//!     .and_where(Wizard::NAME, "like", "Harry%")
//!     .compile()?;
//! assert_eq!(
//!     query.sql,
//!     r#"select "wizard"."name" from "wizard" where "wizard"."house_id" = ? and "wizard"."name" like ?"#
//! );
//! # Ok::<(), kiseri::Error>(())
//! ```
//!
//! A value of the wrong type is a compile error:
//!
//! ```compile_fail
//! # use kiseri::Kiseri;
//! # use kiseri::table::{Column, Table, TableRef};
//! # use kiseri_sqlite::SqliteDialect;
//! # struct Wizard;
//! # impl Table for Wizard {
//! #     fn table_name() -> &'static str { "wizard" }
//! #     fn column_names() -> &'static [&'static str] { &["name"] }
//! # }
//! # impl Wizard {
//! #     const TABLE: TableRef<Wizard> = TableRef::new();
//! #     const NAME: Column<Wizard, String> = Column::new("name");
//! # }
//! # let db = Kiseri::new(SqliteDialect::compile_only());
//! // `name` holds text, not a number.
//! let _ = db.select_from(Wizard::TABLE).and_where(Wizard::NAME, "=", 5);
//! ```
//!
//! So is a join between columns of two value types:
//!
//! ```compile_fail
//! # use kiseri::Kiseri;
//! # use kiseri::table::{Column, Table, TableRef};
//! # use kiseri_sqlite::SqliteDialect;
//! # struct Wizard;
//! # impl Table for Wizard {
//! #     fn table_name() -> &'static str { "wizard" }
//! #     fn column_names() -> &'static [&'static str] { &["house_id"] }
//! # }
//! # struct House;
//! # impl Table for House {
//! #     fn table_name() -> &'static str { "house" }
//! #     fn column_names() -> &'static [&'static str] { &["name"] }
//! # }
//! # impl Wizard {
//! #     const TABLE: TableRef<Wizard> = TableRef::new();
//! #     const HOUSE_ID: Column<Wizard, i64> = Column::new("house_id");
//! # }
//! # impl House {
//! #     const TABLE: TableRef<House> = TableRef::new();
//! #     const NAME: Column<House, String> = Column::new("name");
//! # }
//! # let db = Kiseri::new(SqliteDialect::compile_only());
//! // An integer key against a text column.
//! let _ = db.select_from(Wizard::TABLE).inner_join(House::TABLE, Wizard::HOUSE_ID, House::NAME);
//! ```
//!
//! Since v0.1.0.

use std::fmt;
use std::marker::PhantomData;

// The derive that writes a table's handles and implements `Table` and `FromRow`.
#[cfg(feature = "macros")]
pub use kiseri_macros::Table;

use crate::operation_node::{
    ColumnNode, ExpressionNode, ReferenceColumn, ReferenceNode, SchemableIdentifierNode, TableNode,
};
use crate::parser::identifier;
use crate::parser::reference_parser::{IntoNames, IntoReference};
use crate::parser::table_parser::{IntoTable, IntoWriteTable};
use crate::parser::value_parser::IntoOperand;
use crate::query_builder::{AggregateFunctionBuilder, JsonPathBuilder, SelectQueryBuilder};
use crate::{Expression, Result, Value};

/// A table, as the type that its handles are named by: the name it has in the database, its
/// schema, and its columns.
///
/// Implement it on a plain struct, and write the handles as constants (see the [module
/// docs](self)).
///
/// Since v0.1.0.
pub trait Table {
    /// The table name, as the database has it.
    ///
    /// Since v0.1.0.
    fn table_name() -> &'static str;

    /// The schema the table lives in, or `None` for the connection's default.
    ///
    /// Since v0.1.0.
    fn schema_name() -> Option<&'static str> {
        None
    }

    /// The column names, in the order the table declares them.
    ///
    /// Since v0.1.0.
    fn column_names() -> &'static [&'static str];
}

/// The handle of a table: a zero-sized value that builders take where they take a table name.
///
/// `from`, the joins, and `update_table` accept it, and it writes the table with its schema when
/// [`Table::schema_name`] returns one. It never carries an alias.
///
/// Since v0.1.0.
pub struct TableRef<T>(PhantomData<fn() -> T>);

impl<T> TableRef<T> {
    /// A handle of the table `T`, usable in a `const`.
    ///
    /// Since v0.1.0.
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<T> Default for TableRef<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Clone for TableRef<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for TableRef<T> {}

impl<T> PartialEq for TableRef<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T> Eq for TableRef<T> {}

impl<T: Table> fmt::Debug for TableRef<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TableRef")
            .field(&qualified_table(T::schema_name(), T::table_name()))
            .finish()
    }
}

/// The handle of a column of the table `T`, holding values of the Rust type `V`.
///
/// It writes the table-qualified reference `"table"."column"` (with the schema when the table has
/// one) wherever a builder takes a column, and it holds the right side of `and_where`,
/// `and_where_ref`, `set`, and the join shorthands to `V`:
///
/// - `and_where` and `set` take what fits `V`: a value that converts without loss (`&str` or
///   `String` for a `String` column, any smaller integer for an `i64` column), a list of those for
///   `in`, an [`Expression`], a subquery, or another handle of the same `V`. An `Option<V>` column
///   also takes `Option` values and `None`.
/// - `and_where_ref` and the joins take another handle of the same `V` (or `Option<V>`), a string, or an
///   expression; see [`ComparableWith`].
///
/// Where SQL accepts only a bare column name (the target of a `set`, a conflict target, the
/// columns of an insert or an index), the handle writes `"column"` without its table.
///
/// Since v0.1.0.
pub struct Column<T, V> {
    name: &'static str,
    marker: PhantomData<fn() -> (T, V)>,
}

impl<T, V> Column<T, V> {
    /// A handle of the column `name`, usable in a `const`.
    ///
    /// Since v0.1.0.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            marker: PhantomData,
        }
    }
}

impl<T, V> Clone for Column<T, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, V> Copy for Column<T, V> {}

impl<T, V> PartialEq for Column<T, V> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl<T, V> Eq for Column<T, V> {}

impl<T: Table, V> fmt::Debug for Column<T, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Column")
            .field(&format!("{}.{}", qualified_table(T::schema_name(), T::table_name()), self.name))
            .finish()
    }
}

fn qualified_table(schema: Option<&str>, table: &str) -> String {
    match schema {
        Some(schema) => format!("{schema}.{table}"),
        None => table.to_owned(),
    }
}

fn table_node<T: Table>() -> TableNode {
    TableNode {
        table: SchemableIdentifierNode {
            schema: T::schema_name().map(identifier),
            identifier: identifier(T::table_name()),
        },
    }
}

impl<T: Table> IntoWriteTable for TableRef<T> {
    fn into_aliased_table(self) -> Result<ExpressionNode> {
        Ok(ExpressionNode::Table(table_node::<T>()))
    }

    fn into_plain_table(self) -> Result<TableNode> {
        Ok(table_node::<T>())
    }
}

impl<T: Table> IntoTable for TableRef<T> {
    fn into_table(self) -> Result<ExpressionNode> {
        Ok(ExpressionNode::Table(table_node::<T>()))
    }
}

impl<T: Table, V> IntoReference for Column<T, V> {
    type Operand = V;

    fn into_reference(self) -> Result<ExpressionNode> {
        Ok(ExpressionNode::Reference(ReferenceNode {
            column: ReferenceColumn::Column(ColumnNode {
                column: identifier(self.name),
            }),
            table: Some(table_node::<T>()),
        }))
    }

    fn into_bare_reference(self) -> Result<ExpressionNode> {
        Ok(ExpressionNode::Reference(ReferenceNode {
            column: ReferenceColumn::Column(ColumnNode {
                column: identifier(self.name),
            }),
            table: None,
        }))
    }
}

impl<T: Table, V> IntoNames for Column<T, V> {
    fn into_names(self) -> Vec<String> {
        vec![format!(
            "{}.{}",
            qualified_table(T::schema_name(), T::table_name()),
            self.name
        )]
    }

    fn into_bare_names(self) -> Vec<String> {
        vec![self.name.to_owned()]
    }
}

impl<T: Table, V, const N: usize> IntoNames for [Column<T, V>; N] {
    fn into_names(self) -> Vec<String> {
        self.into_iter().flat_map(IntoNames::into_names).collect()
    }

    fn into_bare_names(self) -> Vec<String> {
        self.into_iter().flat_map(IntoNames::into_bare_names).collect()
    }
}

impl<T: Table, V> IntoNames for Vec<Column<T, V>> {
    fn into_names(self) -> Vec<String> {
        self.into_iter().flat_map(IntoNames::into_names).collect()
    }

    fn into_bare_names(self) -> Vec<String> {
        self.into_iter().flat_map(IntoNames::into_bare_names).collect()
    }
}

/// The value type of a reference that holds values of any type: a string, an [`Expression`], a
/// subquery. A comparison against it takes any operand, as every builder did before the typed
/// handles.
///
/// Since v0.1.0.
pub enum Untyped {}

/// What may stand on the right of a comparison against a reference whose value type is `C`
/// ([`IntoReference::Operand`]).
///
/// - For [`Untyped`], every [`IntoOperand`].
/// - For the value type `V` of a [`Column`], what fits `V`: the types that convert to it without
///   loss (`&str` and `String` for `String`; `i8`, `i16`, `i32`, `u8`, `u16`, `u32`, and `i64` for
///   `i64`; the same for `Option<V>`, with `Option<X>` and `None` besides), a list of them (`Vec`,
///   an array, or a slice, for `in`), an [`Expression`], a list of expressions, a subquery, an
///   aggregate or JSON path builder, and a [`Column`] of the same `V`.
///
/// The types of `V` are the ones `FromValue` reads: the integers, `bool`, `f64`, `String`,
/// `Vec<u8>`, and [`Value`], with `serde_json::Value`, `uuid::Uuid`, and the `jiff` types under
/// their features, and `Option` of each. A column of another type takes no value on the right of
/// `and_where`; compare it through `and_where_ref` or an [`Expression`].
///
/// Since v0.1.0.
pub trait OperandFor<C: ?Sized> {
    /// Parses the operand into a node, or returns the error it carries.
    ///
    /// Since v0.1.0.
    fn into_operand_for(self) -> Result<ExpressionNode>;
}

impl<O: IntoOperand> OperandFor<Untyped> for O {
    fn into_operand_for(self) -> Result<ExpressionNode> {
        self.into_operand()
    }
}

/// Which value types may meet in a comparison of two references ([`IntoReference::Operand`]): the
/// type of the right side is `ComparableWith` the type of the left.
///
/// - [`Untyped`] meets every type, and every type meets [`Untyped`]: a string or an expression
///   beside a handle is unchecked.
/// - A type meets itself, and `Option<V>` meets `V` in both directions, so a nullable foreign key
///   joins its primary key.
///
/// Two handles of different types, as `i64` and `String`, do not meet. The impls for the types of
/// [`OperandFor`] are in the same table.
///
/// Since v0.1.0.
pub trait ComparableWith<L: ?Sized> {}

impl<V: ?Sized> ComparableWith<V> for V {}

// What a column of type `$c` takes: the scalar types `$x` alone and in lists, and the types that
// stand for an expression. A blanket `X: Into<V>` would overlap with the `Untyped` impl and with
// these, so the table is spelled out per value type.
macro_rules! operands_for {
    ($c:ty; $($x:ty),+) => {$(
        impl OperandFor<$c> for $x {
            fn into_operand_for(self) -> Result<ExpressionNode> {
                self.into_operand()
            }
        }

        impl OperandFor<$c> for Vec<$x> {
            fn into_operand_for(self) -> Result<ExpressionNode> {
                self.into_operand()
            }
        }

        impl<const N: usize> OperandFor<$c> for [$x; N] {
            fn into_operand_for(self) -> Result<ExpressionNode> {
                self.into_operand()
            }
        }

        impl OperandFor<$c> for &[$x] {
            fn into_operand_for(self) -> Result<ExpressionNode> {
                self.into_operand()
            }
        }
    )+

    impl OperandFor<$c> for Expression {
        fn into_operand_for(self) -> Result<ExpressionNode> {
            self.into_operand()
        }
    }

    impl OperandFor<$c> for Vec<Expression> {
        fn into_operand_for(self) -> Result<ExpressionNode> {
            self.into_operand()
        }
    }

    impl OperandFor<$c> for SelectQueryBuilder {
        fn into_operand_for(self) -> Result<ExpressionNode> {
            self.into_operand()
        }
    }

    impl OperandFor<$c> for AggregateFunctionBuilder {
        fn into_operand_for(self) -> Result<ExpressionNode> {
            self.into_operand()
        }
    }

    impl OperandFor<$c> for JsonPathBuilder {
        fn into_operand_for(self) -> Result<ExpressionNode> {
            self.into_operand()
        }
    }
    };
}

// A column of `$v` and one of `Option<$v>`: the second also takes `Option<$x>`, and a handle of
// either type.
macro_rules! column_type {
    ($v:ty => [$($x:ty),+ $(,)?]) => {
        operands_for!($v; $($x),+);
        operands_for!(Option<$v>; $($x),+);

        $(
            impl OperandFor<Option<$v>> for Option<$x> {
                fn into_operand_for(self) -> Result<ExpressionNode> {
                    self.into_operand()
                }
            }
        )+

        impl ComparableWith<Untyped> for $v {}
        impl ComparableWith<$v> for Untyped {}
        impl ComparableWith<Untyped> for Option<$v> {}
        impl ComparableWith<Option<$v>> for Untyped {}
        impl ComparableWith<Option<$v>> for $v {}
        impl ComparableWith<$v> for Option<$v> {}

        impl<T: Table> OperandFor<$v> for Column<T, $v> {
            fn into_operand_for(self) -> Result<ExpressionNode> {
                self.into_reference()
            }
        }

        impl<T: Table> OperandFor<Option<$v>> for Column<T, $v> {
            fn into_operand_for(self) -> Result<ExpressionNode> {
                self.into_reference()
            }
        }

        impl<T: Table> OperandFor<Option<$v>> for Column<T, Option<$v>> {
            fn into_operand_for(self) -> Result<ExpressionNode> {
                self.into_reference()
            }
        }
    };
}

column_type!(bool => [bool]);
column_type!(i8 => [i8]);
column_type!(i16 => [i8, u8, i16]);
column_type!(i32 => [i8, i16, u8, u16, i32]);
column_type!(i64 => [i8, i16, i32, u8, u16, u32, i64, isize]);
column_type!(isize => [i8, i16, u8, isize]);
column_type!(u8 => [u8]);
column_type!(u16 => [u8, u16]);
column_type!(u32 => [u8, u16, u32]);
column_type!(u64 => [u8, u16, u32]);
column_type!(usize => [u8, u16]);
column_type!(f64 => [f32, f64, i8, i16, i32, u8, u16, u32]);
column_type!(String => [&str, String]);
column_type!(Vec<u8> => [Value]);
column_type!(Value => [bool, i8, i16, i32, i64, isize, u8, u16, u32, f32, f64, &str, String, Value]);
#[cfg(feature = "json")]
column_type!(serde_json::Value => [serde_json::Value]);
#[cfg(feature = "uuid")]
column_type!(uuid::Uuid => [uuid::Uuid]);
#[cfg(feature = "jiff")]
column_type!(jiff::civil::Date => [jiff::civil::Date]);
#[cfg(feature = "jiff")]
column_type!(jiff::civil::Time => [jiff::civil::Time]);
#[cfg(feature = "jiff")]
column_type!(jiff::civil::DateTime => [jiff::civil::DateTime]);
#[cfg(feature = "jiff")]
column_type!(jiff::Timestamp => [jiff::Timestamp]);

/// Doc tests for `#[derive(Table)]`. A `compile_fail` block passes on any compile error, so the
/// first block is the same shape that compiles, and the failing ones name the error they expect
/// where rustc has a code for it.
#[cfg(all(doctest, feature = "macros"))]
mod derive_doctests {
    //! ```
    //! use kiseri::table::Table;
    //! use kiseri::Kiseri;
    //! use kiseri_sqlite::SqliteDialect;
    //!
    //! #[derive(Table)]
    //! #[kiseri(table = "wizard", schema = "hogwarts")]
    //! struct Wizard {
    //!     id: i64,
    //!     first_name: String,
    //! }
    //!
    //! let db = Kiseri::new(SqliteDialect::compile_only());
    //! let query = db
    //!     .select_from(Wizard::TABLE)
    //!     .select(Wizard::FIRST_NAME)
    //!     .and_where(Wizard::ID, "=", 7)
    //!     .compile()?;
    //! assert_eq!(
    //!     query.sql,
    //!     r#"select "hogwarts"."wizard"."first_name" from "hogwarts"."wizard" where "hogwarts"."wizard"."id" = ?"#
    //! );
    //! # Ok::<(), kiseri::Error>(())
    //! ```
    //!
    //! A value of the wrong type for a derived handle:
    //!
    //! ```compile_fail,E0277
    //! use kiseri::table::Table;
    //! use kiseri::Kiseri;
    //! use kiseri_sqlite::SqliteDialect;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     id: i64,
    //!     first_name: String,
    //! }
    //!
    //! let db = Kiseri::new(SqliteDialect::compile_only());
    //! let _ = db.select_from(Wizard::TABLE).and_where(Wizard::FIRST_NAME, "=", 7);
    //! ```
    //!
    //! `Table` implements `FromRow`, so a second `FromRow` derive conflicts with it:
    //!
    //! ```compile_fail,E0119
    //! use kiseri::FromRow;
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table, FromRow)]
    //! struct Wizard {
    //!     id: i64,
    //! }
    //! ```
    //!
    //! `FromRow` refuses the table attributes, and says where they belong:
    //!
    //! ```compile_fail
    //! use kiseri::FromRow;
    //!
    //! #[derive(FromRow)]
    //! #[kiseri(table = "wizard")]
    //! struct Wizard {
    //!     id: i64,
    //! }
    //! ```
    //!
    //! An unknown container attribute:
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! #[kiseri(name = "wizard")]
    //! struct Wizard {
    //!     id: i64,
    //! }
    //! ```
    //!
    //! An empty table name:
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! #[kiseri(table = "")]
    //! struct Wizard {
    //!     id: i64,
    //! }
    //! ```
    //!
    //! A generic struct, an enum, and a tuple struct are not tables:
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! struct Wizard<T> {
    //!     id: T,
    //! }
    //! ```
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! enum House {
    //!     Gryffindor,
    //! }
    //! ```
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! struct Wizard(i64);
    //! ```
    //!
    //! Two fields for one column:
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     id: i64,
    //!     #[kiseri(rename = "id")]
    //!     wizard_id: i64,
    //! }
    //! ```
    //!
    //! A field named `table` would be the handle of the table:
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     table: String,
    //! }
    //! ```
    //!
    //! The structs for writes: `NewWizard` has every field but the generated ones, `WizardPatch` makes
    //! each one an `Option`:
    //!
    //! ```
    //! use kiseri::table::Table;
    //! use kiseri::Kiseri;
    //! use kiseri_postgres::PostgresDialect;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     #[kiseri(generated)]
    //!     id: i64,
    //!     first_name: String,
    //!     #[kiseri(db_default)]
    //!     year: i32,
    //! }
    //!
    //! let db = Kiseri::new(PostgresDialect::compile_only());
    //! let insert = db
    //!     .insert_into(Wizard::TABLE)
    //!     .values(NewWizard { first_name: "Hermione".into(), year: None })
    //!     .compile()?;
    //! assert_eq!(insert.sql, r#"insert into "wizard" ("first_name") values ($1)"#);
    //! let update = db
    //!     .update_table(Wizard::TABLE)
    //!     .set_from(WizardPatch { year: Some(5), ..Default::default() })
    //!     .and_where(Wizard::ID, "=", 2)
    //!     .compile()?;
    //! assert_eq!(update.sql, r#"update "wizard" set "year" = $1 where "wizard"."id" = $2"#);
    //! # Ok::<(), kiseri::Error>(())
    //! ```
    //!
    //! A required field cannot be left out of a new row:
    //!
    //! ```compile_fail,E0063
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     first_name: String,
    //!     house_id: i64,
    //! }
    //!
    //! let _ = NewWizard { first_name: "Hermione".into() };
    //! ```
    //!
    //! A generated field is not part of a new row, or of a patch unless it is `updatable`:
    //!
    //! ```compile_fail,E0560
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     #[kiseri(generated)]
    //!     id: i64,
    //!     first_name: String,
    //! }
    //!
    //! let _ = NewWizard { id: 1, first_name: "Hermione".into() };
    //! ```
    //!
    //! ```compile_fail,E0560
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     #[kiseri(generated)]
    //!     id: i64,
    //!     first_name: String,
    //! }
    //!
    //! let _ = WizardPatch { id: Some(1), ..Default::default() };
    //! ```
    //!
    //! `generated` and `db_default` exclude each other, and `updatable` needs `generated`:
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     #[kiseri(generated, db_default)]
    //!     id: i64,
    //! }
    //! ```
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     #[kiseri(updatable)]
    //!     id: i64,
    //! }
    //! ```
    //!
    //! `FromRow` has no `generated`, `db_default`, or `updatable`:
    //!
    //! ```compile_fail
    //! use kiseri::FromRow;
    //!
    //! #[derive(FromRow)]
    //! struct Wizard {
    //!     #[kiseri(generated)]
    //!     id: i64,
    //! }
    //! ```
    //!
    //! A write statement takes a table, not an aliased subquery:
    //!
    //! ```compile_fail,E0277
    //! use kiseri::Kiseri;
    //! use kiseri_sqlite::SqliteDialect;
    //!
    //! let db = Kiseri::new(SqliteDialect::compile_only());
    //! let _ = db.insert_into(db.select_from("wizard").select_all().as_("w"));
    //! ```
    //!
    //! A handle of a text column does not meet one of an integer column:
    //!
    //! ```compile_fail
    //! use kiseri::table::Table;
    //! use kiseri::Kiseri;
    //! use kiseri_sqlite::SqliteDialect;
    //!
    //! #[derive(Table)]
    //! struct Wizard {
    //!     id: i64,
    //!     first_name: String,
    //! }
    //!
    //! let db = Kiseri::new(SqliteDialect::compile_only());
    //! let _ = db.select_from(Wizard::TABLE).and_where_ref(Wizard::ID, "=", Wizard::FIRST_NAME);
    //! ```
}
