use super::pieces::{Literal, Piece};

const OPENS: &[&str] = &[
    "alter", "attach", "begin", "call", "comment", "copy", "create", "delete", "drop", "explain", "grant", "insert",
    "listen", "merge", "notify", "pragma", "replace", "revoke", "select", "show", "truncate", "update", "vacuum",
    "values", "with",
];

const CATALOGS: &[&str] = &[
    "information_schema",
    "sqlite_master",
    "sqlite_schema",
    "pragma_",
    "pragma table_",
    "pragma index_",
    "pragma foreign_key_",
    "to_regclass",
    "::regclass",
    "current_setting",
    "set_config",
];

#[derive(Clone, Copy, PartialEq)]
enum Inside {
    Sql,
    Text,
    Name(char),
    Line,
    Block,
}

pub fn values(pieces: &[Piece]) -> Vec<u32> {
    if !opens(pieces) || pieces.iter().any(asks_the_catalog) {
        return Vec::new();
    }
    let mut inside = Inside::Sql;
    let mut found = Vec::new();
    let mut before = String::new();
    for piece in pieces {
        match piece {
            Piece::Text(literal) => {
                let text = plain(*literal);
                inside = after(&text, inside);
                before.push_str(&text);
            }
            Piece::Value(value) if inside == Inside::Text && !json_path(&before) => found.push(*value),
            Piece::Value(_) => {}
        }
    }
    found
}

fn json_path(before: &str) -> bool {
    let Some((sql, text)) = before.rsplit_once('\'') else {
        return false;
    };
    text.starts_with('$')
        || ["->", "->>", "#>", "#>>"]
            .iter()
            .any(|arrow| sql.trim_end().ends_with(arrow))
}

fn asks_the_catalog(piece: &Piece) -> bool {
    let Piece::Text(literal) = piece else { return false };
    let text = literal.text.to_ascii_lowercase();
    let system = text.match_indices("pg_").any(|(at, _)| {
        let named = !text[..at].ends_with(|letter: char| letter.is_alphanumeric() || letter == '_');
        named
            && !["notify", "advisory", "try_"]
                .iter()
                .any(|act| text[at + 3..].starts_with(act))
    });
    system || CATALOGS.iter().any(|name| text.contains(name))
}

pub fn opens(pieces: &[Piece]) -> bool {
    let first = pieces.iter().find_map(|piece| match piece {
        Piece::Text(text) => Some(plain(*text)).filter(|text| !text.trim().is_empty()),
        Piece::Value(_) => Some(String::new()),
    });
    let text = first.unwrap_or_default();
    let word: String = text
        .trim_start()
        .chars()
        .take_while(|letter| letter.is_ascii_alphabetic())
        .collect();
    OPENS.contains(&word.to_ascii_lowercase().as_str())
}

fn plain(literal: Literal) -> String {
    if literal.raw {
        return literal.text.to_string();
    }
    let mut text = String::new();
    let mut letters = literal.text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('n') => text.push('\n'),
                Some('t' | 'r' | '\n') => text.push(' '),
                Some(other) => text.push(other),
                None => {}
            },
            other => text.push(other),
        }
    }
    text
}

fn after(text: &str, before: Inside) -> Inside {
    let mut inside = before;
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let next = letters.peek().copied();
        inside = match (inside, letter) {
            (Inside::Sql, '\'') => Inside::Text,
            (Inside::Sql, '"' | '`') => Inside::Name(letter),
            (Inside::Sql, '-') if next == Some('-') => Inside::Line,
            (Inside::Sql, '/') if next == Some('*') => Inside::Block,
            (Inside::Text, '\'') => Inside::Sql,
            (Inside::Name(quote), _) if quote == letter => Inside::Sql,
            (Inside::Line, '\n') => Inside::Sql,
            (Inside::Block, '*') if next == Some('/') => Inside::Sql,
            _ => inside,
        };
    }
    inside
}
