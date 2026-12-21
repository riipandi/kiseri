//! Finding a second statement in one SQL text.
//!
//! `duckdb-rs` splits a text into its statements and runs every one of them, the last through the
//! prepared statement and the others before it, so a text with a second statement in it would run
//! that statement unseen. The driver scans for it first, before anything reaches DuckDB.
//!
//! The scan only has to be sure of what it takes for a string, an identifier, or a comment: a
//! region it takes for text that DuckDB reads as SQL could hide a `;` and let a statement
//! through, while a region it reads as SQL that DuckDB takes for text only refuses a text that is
//! fine. So it recognizes the three quotes (`'`, `"`, and the backtick DuckDB 2.0 also reads as an
//! identifier quote) and the two comment forms, and nothing else: a backslash does not escape in a
//! quoted run, a block comment does not nest, and a dollar-quoted string (`$$ ... $$`) is not
//! recognized at all. A text that holds a `$tag$` opener refuses any `;` before its end, since the
//! scan cannot tell what the string holds.

/// Whether `sql` holds anything but whitespace, comments, and `;` after its first statement.
pub(crate) fn has_second_statement(sql: &str) -> bool {
    let bytes = sql.as_bytes();
    let mut done = false;
    let mut dollar_quote = false;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        match byte {
            b'-' if bytes.get(i + 1) == Some(&b'-') => {
                // A line comment ends at either line break, so the text after a lone `\r` counts.
                i += bytes[i..]
                    .iter()
                    .position(|&b| b == b'\n' || b == b'\r')
                    .unwrap_or(bytes.len() - i);
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                // An unterminated comment runs to the end of the text.
                i = sql[i + 2..].find("*/").map_or(bytes.len(), |end| i + 2 + end + 2);
                continue;
            }
            b';' => done = true,
            b'\'' | b'"' | b'`' => {
                i = skip_quoted(bytes, i, byte);
                if done {
                    return true;
                }
                continue;
            }
            b'$' if opens_dollar_quote(&bytes[i + 1..]) => {
                dollar_quote = true;
                if done {
                    return true;
                }
            }
            b if b.is_ascii_whitespace() => {}
            _ => {
                if done {
                    return true;
                }
            }
        }
        i += 1;
    }
    dollar_quote && has_semicolon_before_the_end(sql)
}

/// Whether the text after a `$` is a tag and a closing `$`: `$$`, `$tag$`.
fn opens_dollar_quote(rest: &[u8]) -> bool {
    let tag = rest
        .iter()
        .take_while(|&&b| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80)
        .count();
    rest.get(tag) == Some(&b'$')
}

/// Whether a `;` stands anywhere before the trailing run of `;` and whitespace.
fn has_semicolon_before_the_end(sql: &str) -> bool {
    sql.trim_end_matches(|c: char| c == ';' || c.is_whitespace())
        .contains(';')
}

/// The index after the quoted run that starts at `start`; a doubled quote inside stays in the run.
fn skip_quoted(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == quote {
            if bytes.get(i + 1) == Some(&quote) {
                i += 2;
                continue;
            }
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::has_second_statement as second;

    #[test]
    fn one_statement_passes_with_any_ending() {
        assert!(!second("select 1"));
        assert!(!second("select 1;"));
        assert!(!second("select 1 ;  ;\n"));
        assert!(!second("select 1; -- the rest is a comment"));
        assert!(!second("select 1; /* and this */ "));
        assert!(!second(""));
    }

    #[test]
    fn a_second_statement_is_found() {
        assert!(second("select 1; select 2"));
        assert!(second("select 1;drop table spell"));
        assert!(second("select 1; -- note\n drop table spell"));
        assert!(second("select 1; -- note\r drop table spell"));
        assert!(second("select 1; 'x'"));
        assert!(second("select 1; \"spell\""));
        assert!(second("select 1; `spell`"));
        assert!(second("select 1; (select 2)"));
        assert!(second("select 1; $1"));
    }

    #[test]
    fn semicolons_in_quotes_and_comments_do_not_count() {
        assert!(!second("select 'a; b' from t"));
        assert!(!second(r#"select "a;b" from t"#));
        assert!(!second("select `a;b` from t"));
        assert!(!second("select 'it''s; fine' from t"));
        assert!(!second("select 1 -- a; b\n from t"));
        assert!(!second("select 1 /* a; b */ from t"));
        assert!(!second("select 1; /* unterminated"));
        assert!(second("select 'a'; select 'b'"));
    }

    #[test]
    fn a_backslash_does_not_escape_a_quote() {
        // DuckDB reads `'a\'` as the string `a\`, so the `;` after it ends the statement.
        assert!(second(r"select 'a\'; drop table spell; select '"));
        assert!(second(r"select E'a\'; drop table spell; select '"));
        assert!(!second(r"select 'a\\b; c' from t"));
    }

    #[test]
    fn a_block_comment_does_not_nest() {
        // Read as nested, the `;` would hide in the comment; the scan reads it as code.
        assert!(second("select 1 /* a /* b */ ; drop table spell */ from t"));
        assert!(second("select 1; /* a */ drop table spell"));
    }

    #[test]
    fn a_dollar_quote_with_a_semicolon_is_refused() {
        assert!(second("select $$a;b$$"));
        assert!(second("select $tag$a;b$tag$ from t"));
        assert!(second("select $$it's$$; drop table spell; select '$$'"));
        assert!(!second("select $$a b$$ from t"));
        assert!(!second("select $$a b$$;"));
        assert!(!second("select $1, $2 from t where a = $name"));
        assert!(!second("select 1 as \"$$\" -- $$; x"));
    }

    #[test]
    fn a_backtick_or_a_double_quote_hides_a_single_quote() {
        assert!(second("select `a'`; drop table spell; select `'b`"));
        assert!(second("select \"a'\"; drop table spell; select \"'b\""));
    }

    /// Texts built from the tokens that open and close quotes and comments are run on DuckDB, with
    /// every real statement an insert into a marker table. Whenever the engine runs two inserts,
    /// the scanner must have refused the text: a refusal the engine would not have needed is
    /// safe, a miss is not.
    #[test]
    fn the_scanner_never_misses_a_second_statement_the_engine_runs() {
        const TOKENS: &[&str] = &[
            "'",
            "\"",
            "`",
            "$$",
            "$a$",
            "--",
            "/*",
            "*/",
            "\\",
            ";",
            "\n",
            "\r",
            " ",
            "E'",
            "x",
            "$1",
            "insert into m values (2)",
            "insert into m values (3)",
            "select 1",
            "(",
            ")",
            "''",
            "\"\"",
            ";",
            ";",
            ";insert into m values (2)",
            "\n;insert into m values (3)",
        ];
        let connection = duckdb::Connection::open_in_memory().expect("opens");
        connection.execute_batch("create table m (n integer)").expect("creates");

        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move |bound: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % bound as u64) as usize
        };
        let (mut ran_two, mut refused_without_need) = (0, 0);
        for _ in 0..1_500 {
            let mut text = String::from("insert into m values (1)");
            for _ in 0..1 + next(9) {
                text.push_str(TOKENS[next(TOKENS.len())]);
            }
            let _ = connection.execute_batch(&text);
            let inserted: i64 = connection
                .query_row("select count(*) from m", [], |row| row.get(0))
                .expect("counts");
            connection.execute_batch("delete from m").expect("clears");
            if inserted >= 2 {
                ran_two += 1;
                assert!(second(&text), "the engine ran {inserted} statements of {text:?}");
            } else if second(&text) {
                refused_without_need += 1;
            }
        }
        assert!(ran_two > 20, "the generator found only {ran_two} multi-statement texts");
        eprintln!("{ran_two} texts ran two statements; {refused_without_need} others were refused too");
    }
}
