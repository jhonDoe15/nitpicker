use super::super::sql::{Kind, Token};

pub fn skip(tokens: &[Token], at: &mut usize, words: &[&str]) {
    while tokens
        .get(*at)
        .is_some_and(|token| words.iter().any(|word| token.is(word)))
    {
        *at += 1;
    }
}

pub fn named(tokens: &[Token], at: &mut usize) -> Option<String> {
    let mut parts = Vec::new();
    loop {
        let token = tokens
            .get(*at)
            .filter(|token| matches!(token.kind, Kind::Word | Kind::Name))?;
        parts.push(token.text.clone());
        *at += 1;
        if !tokens.get(*at).is_some_and(|next| next.is(".")) {
            break;
        }
        *at += 1;
    }
    if parts.len() > 1 && parts[0] == "public" {
        parts.remove(0);
    }
    Some(parts.join("."))
}

pub fn parts(tokens: &[Token]) -> Vec<&[Token]> {
    let mut depth = 0_i32;
    let mut start = 0;
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        depth +=
            i32::from(token.is("(") || token.is("[")) - i32::from(token.is(")") || token.is("]"));
        if depth == 0 && token.is(",") {
            found.push(&tokens[start..at]);
            start = at + 1;
        }
    }
    found.push(&tokens[start..]);
    found
}

pub fn outside_parentheses(tokens: &[Token]) -> Vec<&Token> {
    let mut depth = 0_i32;
    tokens
        .iter()
        .filter(|token| {
            depth += i32::from(token.is("(")) - i32::from(token.is(")"));
            depth == 0
        })
        .collect()
}
