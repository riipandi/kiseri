//! The `.env` parser. It never puts a value in an error, so a secret cannot reach the terminal.

use std::collections::HashMap;

/// Parses `.env` text into its variables; the last assignment of a name wins.
///
/// Rules: `KEY=VALUE` per line, an optional `export ` prefix, `#` comments on their own line,
/// single-quoted values taken literally, double-quoted values with the escapes `\n`, `\"`, and
/// `\\`. An unquoted value runs to the end of the line, so a `#` inside it stays. There is no
/// interpolation and no multi-line value. The error is `line N: <what is wrong>`.
pub(crate) fn parse(text: &str) -> Result<HashMap<String, String>, String> {
    let mut vars = HashMap::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = parse_line(line).map_err(|what| format!("line {}: {what}", index + 1))?;
        vars.insert(key, value);
    }
    Ok(vars)
}

fn parse_line(line: &str) -> Result<(String, String), &'static str> {
    let line = match line.strip_prefix("export") {
        Some(rest) if rest.starts_with([' ', '\t']) => rest.trim_start(),
        _ => line,
    };
    let (key, value) = line.split_once('=').ok_or("expected KEY=VALUE")?;
    let key = key.trim();
    if !is_name(key) {
        return Err("the name must be letters, digits, and underscores, and not start with a digit");
    }
    Ok((key.to_owned(), parse_value(value.trim())?))
}

fn is_name(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn parse_value(value: &str) -> Result<String, &'static str> {
    if let Some(rest) = value.strip_prefix('\'') {
        let (body, tail) = rest.split_once('\'').ok_or("a single-quoted value is not closed")?;
        no_trailing(tail)?;
        return Ok(body.to_owned());
    }
    let Some(rest) = value.strip_prefix('"') else {
        return Ok(value.to_owned());
    };
    let mut out = String::new();
    let mut chars = rest.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => {
                no_trailing(&rest[at + 1..])?;
                return Ok(out);
            }
            '\\' => match chars.next() {
                Some((_, 'n')) => out.push('\n'),
                Some((_, '"')) => out.push('"'),
                Some((_, '\\')) => out.push('\\'),
                _ => return Err("a double-quoted value allows only the escapes \\n, \\\", and \\\\"),
            },
            c => out.push(c),
        }
    }
    Err("a double-quoted value is not closed")
}

fn no_trailing(tail: &str) -> Result<(), &'static str> {
    if tail.trim().is_empty() {
        Ok(())
    } else {
        Err("unexpected text after the closing quote")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> String {
        parse(text).unwrap().remove("MAGIC_WORD").unwrap()
    }

    #[test]
    fn reads_plain_pairs_and_skips_comments_and_blank_lines() {
        let vars = parse("# the Chamber\n\nHOUSE=Gryffindor\n  WAND = holly  \n").unwrap();
        assert_eq!(vars["HOUSE"], "Gryffindor");
        assert_eq!(vars["WAND"], "holly");
        assert_eq!(vars.len(), 2);
    }

    #[test]
    fn accepts_an_export_prefix() {
        assert_eq!(one("export MAGIC_WORD=lumos"), "lumos");
        assert_eq!(one("export\tMAGIC_WORD=lumos"), "lumos");
    }

    #[test]
    fn a_name_that_only_starts_with_export_is_not_a_prefix() {
        let vars = parse("EXPORTED=1\nexport_dir=/tmp").unwrap();
        assert_eq!(vars["export_dir"], "/tmp");
        assert_eq!(vars["EXPORTED"], "1");
    }

    #[test]
    fn single_quotes_are_literal() {
        assert_eq!(one(r"MAGIC_WORD='a\nb $HOME # not a comment'"), r"a\nb $HOME # not a comment");
    }

    #[test]
    fn double_quotes_unescape_newline_quote_and_backslash() {
        assert_eq!(one(r#"MAGIC_WORD="line\none \"two\" \\ three""#), "line\none \"two\" \\ three");
    }

    #[test]
    fn an_unquoted_value_keeps_a_hash_and_an_equals_sign() {
        assert_eq!(
            one("MAGIC_WORD=postgres://harry:p#ss=word@localhost/hogwarts"),
            "postgres://harry:p#ss=word@localhost/hogwarts"
        );
    }

    #[test]
    fn an_empty_value_is_allowed() {
        assert_eq!(one("MAGIC_WORD="), "");
        assert_eq!(one("MAGIC_WORD=\"\""), "");
    }

    #[test]
    fn the_last_assignment_wins() {
        assert_eq!(one("MAGIC_WORD=one\nMAGIC_WORD=two"), "two");
    }

    #[test]
    fn a_malformed_line_names_its_number_and_never_its_value() {
        let secret = "s3cr3t-horcrux";
        for (text, line) in [
            ("OK=1\nno equals sign here", 2),
            (&format!("=\"{secret}\""), 1),
            (&format!("1BAD={secret}"), 1),
            (&format!("MAGIC WORD={secret}"), 1),
            (&format!("A=1\nB=2\nMAGIC_WORD=\"{secret}"), 3),
            (&format!("MAGIC_WORD='{secret}"), 1),
            (&format!("MAGIC_WORD=\"{secret}\" tail"), 1),
            (&format!("MAGIC_WORD='{secret}' # tail"), 1),
            (&format!("MAGIC_WORD=\"{secret}\\t\""), 1),
        ] {
            let error = parse(text).unwrap_err();
            assert!(error.starts_with(&format!("line {line}: ")), "{text:?} gave {error:?}");
            assert!(!error.contains(secret), "{error:?} leaks the value");
        }
    }
}
