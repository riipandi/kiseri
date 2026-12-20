//! Mirrors Kysely's `mysql-query-compiler.ts`.

use kiseri::Result;
use kiseri::query_compiler::{Clause, DefaultQueryCompiler};

use super::Flavor;

/// Compiles to MySQL and MariaDB SQL: `?` placeholders and backtick identifiers. A text value written into the
/// SQL (a column default) has `\` and `'` doubled, which is right as long as the session does not
/// set `NO_BACKSLASH_ESCAPES`; the driver removes that mode when it connects. `create index`
/// writes `using <method>` before `on <table>`, an insert with no columns writes `() values ()`,
/// and `cast(.. as text)` is `cast(.. as char)`.
///
/// It refuses what MySQL cannot run with [`Error::UnsupportedClause`](kiseri::Error::UnsupportedClause)
/// when the query compiles: `returning`, `on conflict`, a full join, `filter (where ..)`,
/// `materialized`, `distinct on`, `merge`, `between symmetric`, `insert or <action>`, `from` in an
/// update, `deferrable`, `if not exists` on an index, `drop index if exists`, a partial index, a
/// `with` before an insert, `for no key update` and `for key share`, and an `offset` with no
/// `limit`.
///
/// The compiler of [`MariadbDialect`](crate::MariadbDialect) is this type for MariaDB: it allows
/// `returning` on an insert and a delete and `if exists` and `if not exists` on an index, and it
/// refuses a lateral join and a JSON path (`->` and `->>`), which MariaDB does not run.
///
/// Since v0.3.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct MysqlQueryCompiler {
    flavor: Flavor,
}

impl MysqlQueryCompiler {
    pub(crate) fn for_flavor(flavor: Flavor) -> Self {
        Self { flavor }
    }
}

impl DefaultQueryCompiler for MysqlQueryCompiler {
    fn get_left_identifier_wrapper(&self) -> &'static str {
        "`"
    }

    fn get_right_identifier_wrapper(&self) -> &'static str {
        "`"
    }

    fn get_current_parameter_placeholder(&self, _parameter_number: usize) -> String {
        "?".to_owned()
    }

    fn sanitize_string_literal(&self, value: &str) -> String {
        value.replace('\\', "\\\\").replace('\'', "''")
    }

    // The member sits between double quotes in a JSON path, and the path in a SQL string literal,
    // so each character is escaped for the path first and then for the literal.
    fn sanitize_json_path_member(&self, value: &str) -> String {
        let mut sanitized = String::with_capacity(value.len());
        for c in value.chars() {
            match c {
                '\\' => sanitized.push_str("\\\\\\\\"),
                '\'' => sanitized.push_str("''"),
                '"' => sanitized.push_str("\\\\\""),
                c => sanitized.push(c),
            }
        }
        sanitized
    }

    fn get_cast_data_type(&self, data_type: &str) -> String {
        if data_type == "text" {
            "char".to_owned()
        } else {
            data_type.to_owned()
        }
    }

    fn visit_default_values(&self, sql: &mut String) {
        sql.push_str("() values ()");
    }

    fn index_using_before_on(&self) -> bool {
        true
    }

    // MySQL and MariaDB write the options and the format bare: `explain analyze format=tree ..`.
    fn get_left_explain_options_wrapper(&self) -> &'static str {
        ""
    }

    fn get_explain_option_assignment(&self) -> &'static str {
        "="
    }

    fn get_explain_options_delimiter(&self) -> &'static str {
        " "
    }

    fn get_right_explain_options_wrapper(&self) -> &'static str {
        ""
    }

    fn check_clause(&self, clause: Clause) -> Result<()> {
        let mariadb = self.flavor == Flavor::Mariadb;
        match clause {
            Clause::InsertReturning | Clause::DeleteReturning if mariadb => Ok(()),
            Clause::CreateIndexIfNotExists | Clause::DropIndexIfExists if mariadb => Ok(()),
            Clause::LateralJoin | Clause::JsonPath | Clause::ForShare | Clause::JsonOperatorChain if mariadb => {
                Err(clause.unsupported_by(self.flavor.name()))
            }
            Clause::InsertReturning
            | Clause::UpdateReturning
            | Clause::DeleteReturning
            | Clause::OnConflict
            | Clause::OnConstraint
            | Clause::FullJoin
            | Clause::FilterWhere
            | Clause::MaterializedCte
            | Clause::DistinctOn
            | Clause::MergeInto
            | Clause::BetweenSymmetric
            | Clause::InsertOrAction
            | Clause::UpdateFrom
            | Clause::Deferrable
            | Clause::CreateIndexIfNotExists
            | Clause::DropIndexIfExists
            | Clause::PartialIndex
            | Clause::WithBeforeInsert
            | Clause::KeyRowLock
            | Clause::OffsetWithoutLimit => Err(clause.unsupported_by(self.flavor.name())),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(flavor: Flavor, clause: Clause) -> bool {
        MysqlQueryCompiler::for_flavor(flavor).check_clause(clause).is_err()
    }

    #[test]
    fn mysql_refuses_returning_on_every_statement() {
        for clause in [
            Clause::InsertReturning,
            Clause::UpdateReturning,
            Clause::DeleteReturning,
        ] {
            assert!(refused(Flavor::Mysql, clause), "{clause:?}");
        }
    }

    #[test]
    fn mariadb_takes_returning_on_insert_and_delete_and_refuses_it_on_update() {
        assert!(!refused(Flavor::Mariadb, Clause::InsertReturning));
        assert!(!refused(Flavor::Mariadb, Clause::DeleteReturning));
        assert!(refused(Flavor::Mariadb, Clause::UpdateReturning));
    }

    #[test]
    fn mariadb_takes_if_exists_on_an_index_and_mysql_does_not() {
        for clause in [Clause::CreateIndexIfNotExists, Clause::DropIndexIfExists] {
            assert!(refused(Flavor::Mysql, clause), "{clause:?}");
            assert!(!refused(Flavor::Mariadb, clause), "{clause:?}");
        }
    }

    #[test]
    fn mariadb_refuses_what_its_server_lacks_and_mysql_takes_all_of_it() {
        for clause in [
            Clause::LateralJoin,
            Clause::JsonPath,
            Clause::ForShare,
            Clause::JsonOperatorChain,
        ] {
            assert!(!refused(Flavor::Mysql, clause), "{clause:?}");
            assert!(refused(Flavor::Mariadb, clause), "{clause:?}");
        }
    }

    #[test]
    fn a_refusal_names_the_flavor() {
        let error = MysqlQueryCompiler::for_flavor(Flavor::Mariadb)
            .check_clause(Clause::UpdateReturning)
            .unwrap_err();
        assert!(error.to_string().contains("MariaDB"), "{error}");
    }
}
