//! Finding a second statement in one SQL text.
//!
//! libSQL runs the first statement of a text and drops the rest without an error, where SQLite
//! refuses the text. The driver scans for the tail itself. The rule is SQLite's `sqlite3_complete`:
//! a `;` ends a statement, except inside the `begin ... end` body of `create trigger`, where only
//! the `;` after the closing `end` does.

/// Whether `sql` holds anything but whitespace, comments, and `;` after its first statement.
pub(crate) fn has_second_statement(sql: &str) -> bool {
    let bytes = sql.as_bytes();
    let mut scan = Scan::default();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        match byte {
            b'-' if bytes.get(i + 1) == Some(&b'-') => {
                i += bytes[i..].iter().position(|&b| b == b'\n').unwrap_or(bytes.len() - i);
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                // An unterminated comment runs to the end of the text.
                i = sql[i + 2..].find("*/").map_or(bytes.len(), |end| i + 2 + end + 2);
                continue;
            }
            b';' => scan.semicolon(),
            b'\'' | b'"' | b'`' => {
                i = skip_quoted(bytes, i, byte);
                if scan.other() {
                    return true;
                }
                continue;
            }
            b'[' => {
                i = bytes[i..]
                    .iter()
                    .position(|&b| b == b']')
                    .map_or(bytes.len(), |end| i + end + 1);
                if scan.other() {
                    return true;
                }
                continue;
            }
            b if b.is_ascii_whitespace() => {}
            // A parameter (`$name`, `@name`, `:name`, `#name`) is one token, so a `case` or `end`
            // inside its name is no keyword.
            b'$' | b'@' | b':' | b'#' if bytes.get(i + 1).is_some_and(|&next| is_word_byte(next)) => {
                i += 1;
                while i < bytes.len() && is_word_byte(bytes[i]) {
                    i += 1;
                }
                if scan.other() {
                    return true;
                }
                continue;
            }
            b if b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80 => {
                let start = i;
                while i < bytes.len() && is_word_byte(bytes[i]) {
                    i += 1;
                }
                if scan.word(&sql[start..i]) {
                    return true;
                }
                continue;
            }
            _ => {
                if scan.other() {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

/// A byte that continues a word: SQLite's lexer counts `$` as an identifier character after the
/// first one, so `a$case` is one word.
fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80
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

/// Where the scan is in the first statement.
#[derive(Default)]
struct Scan {
    /// The words of the statement so far, up to the three that tell `create trigger` apart.
    head: Vec<String>,
    /// The statement is a `create trigger` and its `begin` has been seen.
    in_body: bool,
    /// Open `case` expressions in the body, whose `end` does not close it.
    case_depth: usize,
    /// The last token was the `end` that closes the body.
    closed: bool,
    /// A `;` ended the first statement.
    done: bool,
}

impl Scan {
    fn is_trigger(&self) -> bool {
        matches!(
            self.head.iter().map(String::as_str).collect::<Vec<_>>().as_slice(),
            ["create", "trigger", ..] | ["create", "temp" | "temporary", "trigger", ..]
        )
    }

    fn semicolon(&mut self) {
        if self.in_body && !self.closed {
            return;
        }
        self.done = true;
    }

    /// A word. True when it starts a second statement.
    fn word(&mut self, word: &str) -> bool {
        if self.done {
            return true;
        }
        let word = word.to_ascii_lowercase();
        if self.head.len() < 3 {
            self.head.push(word.clone());
        }
        self.closed = false;
        if self.in_body {
            match word.as_str() {
                "case" => self.case_depth += 1,
                "end" if self.case_depth > 0 => self.case_depth -= 1,
                "end" => self.closed = true,
                _ => {}
            }
        } else if word == "begin" && self.is_trigger() {
            self.in_body = true;
        }
        false
    }

    /// A quoted name or string, or punctuation. True when it starts a second statement.
    fn other(&mut self) -> bool {
        self.closed = false;
        self.done
    }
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
        assert!(second("select 1; 'x'"));
        assert!(second("select 1; \"spell\""));
        assert!(second("select 1; (select 2)"));
    }

    #[test]
    fn semicolons_in_quotes_and_comments_do_not_count() {
        assert!(!second("select 'a; b' from t"));
        assert!(!second(r#"select "a;b" from t"#));
        assert!(!second("select `a;b` from t"));
        assert!(!second("select [a;b] from t"));
        assert!(!second("select 'it''s; fine' from t"));
        assert!(!second("select 1 -- a; b\n from t"));
        assert!(!second("select 1 /* a; b */ from t"));
        assert!(!second("select 1; /* unterminated"));
        assert!(second("select 'a'; select 'b'"));
    }

    #[test]
    fn a_trigger_body_with_semicolons_is_one_statement() {
        let trigger = "create trigger wizard_log after insert on wizard begin \
            insert into log (note) values ('new'); \
            update house set size = size + 1 where id = new.house_id; \
            end";
        assert!(!second(trigger));
        assert!(!second(&format!("{trigger};")));
        assert!(!second("CREATE TEMP TRIGGER t AFTER INSERT ON x BEGIN select 1; END; -- done"));
        assert!(!second("create temporary trigger t after insert on x begin select 1; end"));
        assert!(second(&format!("{trigger}; select 1")));
    }

    #[test]
    fn a_case_inside_a_trigger_does_not_end_it() {
        let trigger = "create trigger t after insert on x begin \
            update y set a = case when new.b then 1 else 2 end; \
            select 1; \
            end;";
        assert!(!second(trigger));
        assert!(second(&format!("{trigger} select 2")));
    }

    #[test]
    fn begin_outside_a_trigger_is_just_a_statement() {
        assert!(!second("begin"));
        assert!(second("begin; select 1"));
        assert!(second("begin; end"));
    }

    #[test]
    fn an_end_word_alone_does_not_close_a_body_early() {
        // "ending" is a word of its own, not `end`.
        let trigger = "create trigger t after insert on x begin select ending; select 1; end";
        assert!(!second(trigger));
    }

    #[test]
    fn a_dollar_sign_belongs_to_the_word_it_sits_in() {
        let hidden = "create trigger t after insert on wizard begin select 1 as a$case; end; drop table wizard";
        assert!(second(hidden));
        let one = "create trigger t after insert on wizard begin select 1 as a$case; end";
        assert!(!second(one));
        assert!(!second(&format!("{one};")));
        // The `end` in `$end` would close the body early if `$` split the word.
        assert!(!second(
            "create trigger t after insert on x begin select 1 as a$end; select 2; end"
        ));
    }

    #[test]
    fn a_parameter_is_one_token() {
        for name in ["$case", "@case", ":case", "#case"] {
            let trigger = format!("create trigger t after insert on wizard begin select {name}; select 1; end");
            assert!(!second(&trigger), "{name}");
            assert!(second(&format!("{trigger}; drop table wizard")), "{name}");
        }
        assert!(!second("select $house, @spell, :patronus, #horcrux from wizard"));
        assert!(second("select :end; drop table wizard"));
    }
}
