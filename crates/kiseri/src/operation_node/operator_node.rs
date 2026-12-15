//! Mirrors Kysely's `operation-node/operator-node.ts`.

use std::fmt;
use std::str::FromStr;

use super::RawNode;
use crate::error::Error;
use crate::sql::IntoRawSql;

/// An operator.
///
/// Since v0.1.0.
#[derive(Clone, Debug, PartialEq)]
pub struct OperatorNode {
    /// The operator.
    pub operator: Op,
}

// One table feeds the enum, `Display`, and `FromStr`, so a spelling cannot drift between them.
// `binary` operators parse from text; `other` ones (unary, JSON) are only ever built in code.
macro_rules! operators {
    (
        binary { $($(#[$bmeta:meta])* $bvariant:ident => $bsql:literal,)* }
        other { $($(#[$ometa:meta])* $ovariant:ident => $osql:literal,)* }
    ) => {
        /// A SQL operator, binary or unary.
        ///
        /// Each variant is named after the SQL it emits and displays as that spelling. Parsing a
        /// string with [`FromStr`] accepts the binary operators (comparison, arithmetic, and `||`)
        /// and rejects anything else with [`Error::InvalidOperator`]; the spelling must match
        /// exactly, as the operator list does. [`Op::Custom`] carries any other operator as raw
        /// SQL.
        ///
        /// Since v0.1.0.
        #[derive(Clone, Debug, PartialEq)]
        #[non_exhaustive]
        pub enum Op {
            $($(#[$bmeta])* $bvariant,)*
            $($(#[$ometa])* $ovariant,)*
            /// An operator that is not in the list, as raw SQL; its text is emitted verbatim.
            Custom(RawNode),
        }

        impl Op {
            /// An operator that is not in the list. The text is emitted verbatim, so it takes a
            /// string literal or an `AssertSqlSafe` text, never a bare `String`.
            ///
            /// ```
            /// use kiseri::operation_node::Op;
            ///
            /// assert_eq!(Op::custom("@@").to_string(), "@@");
            /// ```
            ///
            /// A `String` does not compile:
            ///
            /// ```compile_fail
            /// use kiseri::operation_node::Op;
            ///
            /// let user_input = String::from("= 1; drop table wizard; --");
            /// let _ = Op::custom(user_input);
            /// ```
            ///
            /// Since v0.1.0.
            pub fn custom(sql: impl IntoRawSql) -> Self {
                Self::Custom(RawNode::new(sql, Vec::new()))
            }

            /// The SQL spelling, or `None` for [`Op::Custom`].
            pub(crate) fn as_str(&self) -> Option<&'static str> {
                match self {
                    $(Self::$bvariant => Some($bsql),)*
                    $(Self::$ovariant => Some($osql),)*
                    Self::Custom(_) => None,
                }
            }
        }

        impl FromStr for Op {
            type Err = Error;

            fn from_str(text: &str) -> Result<Self, Error> {
                match text {
                    $($bsql => Ok(Self::$bvariant),)*
                    _ => Err(Error::InvalidOperator { operator: text.to_owned() }),
                }
            }
        }
    };
}

operators! {
    binary {
        /// `=`.
        Eq => "=",
        /// `==`.
        DoubleEq => "==",
        /// `!=`.
        NotEq => "!=",
        /// `<>`.
        LtGt => "<>",
        /// `>`.
        Gt => ">",
        /// `>=`.
        Gte => ">=",
        /// `<`.
        Lt => "<",
        /// `<=`.
        Lte => "<=",
        /// `in`.
        In => "in",
        /// `not in`.
        NotIn => "not in",
        /// `is`.
        Is => "is",
        /// `is not`.
        IsNot => "is not",
        /// `like`.
        Like => "like",
        /// `not like`.
        NotLike => "not like",
        /// `match`.
        Match => "match",
        /// `ilike`.
        ILike => "ilike",
        /// `not ilike`.
        NotILike => "not ilike",
        /// `@>`.
        Contains => "@>",
        /// `<@`.
        ContainedBy => "<@",
        /// `^@`.
        StartsWith => "^@",
        /// `&&`.
        Overlaps => "&&",
        /// `?`.
        HasKey => "?",
        /// `?&`.
        HasAllKeys => "?&",
        /// `?|`.
        HasAnyKey => "?|",
        /// `!<`.
        NotLt => "!<",
        /// `!>`.
        NotGt => "!>",
        /// `<=>`.
        Spaceship => "<=>",
        /// `!~`.
        NotRegex => "!~",
        /// `~`.
        Regex => "~",
        /// `~*`.
        RegexI => "~*",
        /// `!~*`.
        NotRegexI => "!~*",
        /// `@@`.
        AtAt => "@@",
        /// `@@@`.
        AtAtAt => "@@@",
        /// `!!`.
        BangBang => "!!",
        /// `<->`.
        LtMinusGt => "<->",
        /// `regexp`.
        Regexp => "regexp",
        /// `is distinct from`.
        IsDistinctFrom => "is distinct from",
        /// `is not distinct from`.
        IsNotDistinctFrom => "is not distinct from",
        /// `+`.
        Plus => "+",
        /// `-`; also the unary minus.
        Minus => "-",
        /// `*`.
        Star => "*",
        /// `/`.
        Slash => "/",
        /// `%`.
        Percent => "%",
        /// `^`.
        Caret => "^",
        /// `&`.
        Ampersand => "&",
        /// `|`.
        Pipe => "|",
        /// `#`.
        Hash => "#",
        /// `<<`.
        ShiftLeft => "<<",
        /// `>>`.
        ShiftRight => ">>",
        /// `||`.
        Concat => "||",
    }
    other {
        /// `->`.
        Arrow => "->",
        /// `->>`.
        ArrowText => "->>",
        /// `between`; the right operand holds the two bounds joined by `and`.
        Between => "between",
        /// `between symmetric`; the right operand holds the two bounds joined by `and`.
        BetweenSymmetric => "between symmetric",
        /// The unary `not`.
        Not => "not",
        /// The unary `exists`.
        Exists => "exists",
        /// The unary `not exists`.
        NotExists => "not exists",
    }
}

impl TryFrom<&str> for Op {
    type Error = Error;

    fn try_from(text: &str) -> Result<Self, Error> {
        text.parse()
    }
}

impl fmt::Display for Op {
    /// Writes the SQL spelling. A custom operator writes its fragments with `?` where its
    /// parameters sit.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Custom(raw) => f.write_str(&raw.sql_fragments().join("?")),
            _ => f.write_str(self.as_str().unwrap_or_default()),
        }
    }
}
