//! Rust names, string literals, and comment lines made from names the database holds. A name is
//! data, not code: whatever it contains, the text written from it must stay valid Rust.

use std::collections::HashSet;

/// Words that cannot be a field name as they are (strict, reserved, and the 2024 edition's `gen`).
const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate", "do", "dyn", "else",
    "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "macro", "match", "mod",
    "move", "mut", "override", "priv", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true",
    "try", "type", "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// Keywords a raw identifier cannot spell.
const NOT_RAW: &[&str] = &["crate", "self", "super"];

/// Type names the generated file already uses, so a table named for one gets a number.
pub(crate) const RESERVED_TYPES: &[&str] = &["Option", "Result", "Self", "String", "Table", "Vec"];

/// A string as a Rust literal. `Debug` for `str` escapes quotes, backslashes, control characters,
/// and every character that is not printable, so the result is one literal on one line.
pub(crate) fn literal(text: &str) -> String {
    format!("{text:?}")
}

/// `firstName` and `first-name` are `first_name`: a lower case word run split at case changes and
/// at every character that is not an ASCII letter or digit. A leading digit gets a `_` before it.
/// `None` when nothing is left.
fn snake(name: &str) -> Option<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_alphanumeric() {
            if c.is_ascii_uppercase() {
                let after_lower = i > 0 && (chars[i - 1].is_ascii_lowercase() || chars[i - 1].is_ascii_digit());
                let acronym_end = i > 0
                    && chars[i - 1].is_ascii_uppercase()
                    && chars.get(i + 1).is_some_and(char::is_ascii_lowercase);
                if (after_lower || acronym_end) && !out.ends_with('_') {
                    out.push('_');
                }
            }
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_end_matches('_');
    if out.is_empty() {
        None
    } else if out.starts_with(|c: char| c.is_ascii_digit()) {
        Some(format!("_{out}"))
    } else {
        Some(out.to_owned())
    }
}

/// `wizard_house` and `wizardHouse` are `WizardHouse`. A leading digit gets a `T` before it.
fn pascal(name: &str) -> Option<String> {
    let mut out = String::new();
    for word in name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.push_str(chars.as_str());
        }
    }
    if out.is_empty() {
        None
    } else if out.starts_with(|c: char| c.is_ascii_digit()) {
        Some(format!("T{out}"))
    } else {
        Some(out)
    }
}

/// The name of one struct field.
pub(crate) struct FieldName {
    /// The identifier as written in the struct, raw (`r#type`) when it is a keyword.
    pub(crate) ident: String,
    /// Whether the column name differs from the identifier, so `#[kiseri(rename)]` is needed.
    pub(crate) rename: bool,
}

/// The field name of `column`, the `position`th (from 1) column of its table, that no earlier field
/// of the table (`used`) has. Names with nothing usable in them become `column_<position>`.
pub(crate) fn field(column: &str, position: usize, used: &mut HashSet<String>) -> FieldName {
    let mut base = snake(column).unwrap_or_else(|| format!("column_{position}"));
    // `TABLE` is the handle of the table, so no field may make a constant of that name.
    if base == "table" {
        base.push('_');
    }
    let mut name = base.clone();
    let mut number = 2;
    // A keyword that a raw identifier cannot spell gets a trailing `_`; a name another field has
    // gets a number.
    loop {
        if NOT_RAW.contains(&name.as_str()) {
            name.push('_');
        } else if used.contains(&name) {
            name = format!("{base}_{number}");
            number += 1;
        } else {
            break;
        }
    }
    used.insert(name.clone());
    let ident = if KEYWORDS.contains(&name.as_str()) {
        format!("r#{name}")
    } else {
        name.clone()
    };
    FieldName {
        rename: name != column,
        ident,
    }
}

/// The struct name of table `name`, the `position`th (from 1). The struct also claims `New<Name>` and
/// `<Name>Patch`, so none of the three is in `used` already; a clash adds a number.
pub(crate) fn type_name(name: &str, position: usize, used: &mut HashSet<String>) -> String {
    let base = pascal(name).unwrap_or_else(|| format!("Table{position}"));
    let triple = |name: &str| [name.to_owned(), format!("New{name}"), format!("{name}Patch")];
    let mut candidate = base.clone();
    let mut number = 2;
    while triple(&candidate).iter().any(|taken| used.contains(taken)) {
        candidate = format!("{base}{number}");
        number += 1;
    }
    used.extend(triple(&candidate));
    candidate
}

/// The lines of a `///` or `//` comment made from `text`: one per line of the text, each with every
/// control character, line separator, and bidirectional override turned into a space, so a database
/// value can neither end the comment nor reorder the code around it.
pub(crate) fn comment_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| {
            let line: String = line
                .chars()
                .map(|c| {
                    let hidden = c.is_control()
                        || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
                    if hidden { ' ' } else { c }
                })
                .collect();
            line.trim_end().to_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field_of(column: &str) -> (String, bool) {
        let name = field(column, 1, &mut HashSet::new());
        (name.ident, name.rename)
    }

    #[test]
    fn a_plain_column_keeps_its_name() {
        assert_eq!(field_of("first_name"), ("first_name".to_owned(), false));
        assert_eq!(field_of("id"), ("id".to_owned(), false));
    }

    #[test]
    fn a_column_that_is_not_snake_case_is_renamed() {
        assert_eq!(field_of("firstName"), ("first_name".to_owned(), true));
        assert_eq!(field_of("HTTPServer"), ("http_server".to_owned(), true));
        assert_eq!(field_of("great hall"), ("great_hall".to_owned(), true));
        assert_eq!(field_of("house-id"), ("house_id".to_owned(), true));
        assert_eq!(field_of("2nd_wand"), ("_2nd_wand".to_owned(), true));
    }

    #[test]
    fn a_keyword_becomes_a_raw_identifier_and_keeps_its_column() {
        assert_eq!(field_of("type"), ("r#type".to_owned(), false));
        assert_eq!(field_of("match"), ("r#match".to_owned(), false));
        assert_eq!(field_of("gen"), ("r#gen".to_owned(), false));
    }

    #[test]
    fn a_keyword_a_raw_identifier_cannot_spell_gets_an_underscore() {
        assert_eq!(field_of("self"), ("self_".to_owned(), true));
        assert_eq!(field_of("super"), ("super_".to_owned(), true));
        assert_eq!(field_of("crate"), ("crate_".to_owned(), true));
    }

    #[test]
    fn the_column_named_table_cannot_make_the_table_handle() {
        assert_eq!(field_of("table"), ("table_".to_owned(), true));
    }

    #[test]
    fn a_column_with_no_usable_character_is_numbered_by_its_position() {
        for column in ["", "_", "--", "\u{540d}\u{524d}"] {
            let name = field(column, 4, &mut HashSet::new());
            assert_eq!(name.ident, "column_4", "{column:?}");
            assert!(name.rename);
        }
        assert_eq!(field_of("\"; drop table wizard; --").0, "drop_table_wizard");
    }

    #[test]
    fn two_columns_that_make_one_name_get_numbers() {
        let mut used = HashSet::new();
        let names: Vec<String> = ["Name", "name", "NAME", "name_2"]
            .iter()
            .enumerate()
            .map(|(i, column)| field(column, i + 1, &mut used).ident)
            .collect();
        assert_eq!(names, ["name", "name_2", "name_3", "name_2_2"]);
    }

    #[test]
    fn every_field_name_is_a_valid_identifier() {
        let mut used = HashSet::new();
        for (i, column) in [
            "a\nb",
            "x\u{0}y",
            "é",
            "1",
            "if",
            "Self",
            "r#type",
            "a b'c",
            "\u{202e}x",
            "ß",
        ]
        .iter()
        .enumerate()
        {
            let name = field(column, i + 1, &mut used).ident;
            let bare = name.trim_start_matches("r#");
            assert!(
                bare.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && !bare.is_empty()
                    && !bare.starts_with(|c: char| c.is_ascii_digit()),
                "{column:?} -> {name}"
            );
        }
    }

    #[test]
    fn table_names_become_pascal_case_and_stay_apart() {
        let mut used: HashSet<String> = RESERVED_TYPES.iter().map(|name| (*name).to_owned()).collect();
        let mut name = |table: &str| type_name(table, 1, &mut used);
        assert_eq!(name("wizard"), "Wizard");
        assert_eq!(name("wizard_house"), "WizardHouse");
        assert_eq!(name("wizardHouse"), "WizardHouse2");
        assert_eq!(name("2fa"), "T2fa");
        assert_eq!(name("great hall"), "GreatHall");
        // `NewWizard` and `WizardPatch` are taken by the first struct.
        assert_eq!(name("new_wizard"), "NewWizard2");
        assert_eq!(name("option"), "Option2");
        assert_eq!(name("table"), "Table2");
        assert_eq!(name("self"), "Self2");
        assert_eq!(name("--"), "Table1");
    }

    #[test]
    fn a_literal_is_one_valid_line() {
        assert_eq!(literal("wizard"), "\"wizard\"");
        assert_eq!(literal("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(literal("a\nb\r\u{0}\u{202e}"), "\"a\\nb\\r\\0\\u{202e}\"");
    }

    #[test]
    fn a_comment_cannot_leave_its_line() {
        assert_eq!(comment_lines("Hermione's wand"), ["Hermione's wand"]);
        assert_eq!(comment_lines("one\ntwo\r\nthree"), ["one", "two", "three"]);
        assert_eq!(comment_lines("a\u{0}b\u{2028}c\u{202e}d\r e"), ["a b c d  e"]);
        assert!(
            comment_lines("x\u{0085}y")
                .iter()
                .all(|line| !line.contains('\u{0085}'))
        );
    }
}
