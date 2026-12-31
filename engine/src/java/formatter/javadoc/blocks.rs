//! What is made of the tokens before they are written: joined words, paragraphs, and code moved to the left.
use super::token::{Kind, Token};
use std::collections::VecDeque;

type Tokens = VecDeque<Token>;

fn is(tokens: &Tokens, kind: Kind) -> bool {
    tokens.front().is_some_and(|token| token.kind == kind)
}

fn take(tokens: &mut Tokens, found: &mut Vec<Token>) {
    found.extend(tokens.pop_front());
}

pub fn arranged(tokens: Vec<Token>) -> Vec<Token> {
    [joined, with_paragraphs, with_link_breaks, with_code_to_the_left]
        .into_iter()
        .fold(tokens, |tokens, step| step(tokens.into()))
}

/// Joins literals that follow each other, and one that starts with `@` with the literal before its space, so that
/// it never starts a line.
fn joined(mut tokens: Tokens) -> Vec<Token> {
    let mut found = Vec::new();
    let mut literal = String::new();
    while let Some(token) = tokens.pop_front() {
        if token.kind == Kind::Literal {
            literal.push_str(&token.text);
            continue;
        }
        if literal.is_empty() {
            found.push(token);
            continue;
        }
        tokens.push_front(token);
        let mut space = String::new();
        while is(&tokens, Kind::Space) {
            space.extend(tokens.pop_front().map(|token| token.text));
        }
        if let Some(next) = tokens.pop_front_if(|next| next.kind == Kind::Literal && next.text.starts_with('@')) {
            literal.push(' ');
            literal.push_str(&next.text);
            continue;
        }
        found.push(Token {
            kind: Kind::Literal,
            text: std::mem::take(&mut literal),
        });
        if !space.is_empty() {
            found.push(Token {
                kind: Kind::Space,
                text: space,
            });
        }
    }
    found
}

/// Starts a paragraph where a blank line stands between two literals.
fn with_paragraphs(mut tokens: Tokens) -> Vec<Token> {
    let mut found = Vec::new();
    while let Some(token) = tokens.pop_front() {
        let is_literal = token.kind == Kind::Literal;
        found.push(token);
        let has_blank_line = |next: &Token| next.kind == Kind::Space && next.text.matches('\n').count() > 1;
        if is_literal && tokens.front().is_some_and(has_blank_line) {
            take(&mut tokens, &mut found);
            if is(&tokens, Kind::Literal) {
                found.push(Token::new(Kind::ParagraphOpen, "<p>"));
            }
        }
    }
    found
}

/// Drops the space behind `href=...>`, where a line may still break.
fn with_link_breaks(mut tokens: Tokens) -> Vec<Token> {
    let mut found = Vec::new();
    while let Some(token) = tokens.pop_front() {
        let is_link = token.kind == Kind::Literal
            && token
                .text
                .strip_prefix("href=")
                .and_then(|rest| rest.strip_suffix('>'))
                .is_some_and(|to| !to.contains('>'));
        found.push(token);
        if let Some(space) = tokens.pop_front_if(|next| is_link && next.kind == Kind::Space) {
            found.push(Token {
                kind: Kind::OptionalBreak,
                ..space
            });
        }
    }
    found
}

fn with_code_to_the_left(mut tokens: Tokens) -> Vec<Token> {
    let mut found = Vec::new();
    while let Some(token) = tokens.pop_front() {
        let is_pre = token.kind == Kind::PreOpen;
        found.push(token);
        if !is_pre {
            continue;
        }
        let mut newlines = Vec::new();
        while is(&tokens, Kind::ForcedNewline) {
            take(&mut tokens, &mut newlines);
        }
        let is_code =
            |next: &mut Token| next.kind == Kind::Literal && next.text.trim_start_matches([' ', '\t']) == "{@code";
        match tokens.pop_front_if(is_code) {
            Some(code) => {
                found.push(Token::new(Kind::Literal, code.text.trim_matches([' ', '\t'])));
                code_block(&mut tokens, &mut found);
            }
            None => {
                found.append(&mut newlines);
                take(&mut tokens, &mut found);
            }
        }
    }
    found
}

fn code_block(tokens: &mut Tokens, found: &mut Vec<Token>) {
    let end = tokens
        .iter()
        .position(|token| token.kind == Kind::PreClose)
        .unwrap_or(tokens.len());
    let mut code: Tokens = tokens.drain(..end).collect();
    while is(&code, Kind::ForcedNewline) {
        code.pop_front();
    }
    while code.pop_back_if(|last| last.kind == Kind::ForcedNewline).is_some() {}
    if code.is_empty() {
        return;
    }
    let brace = code.pop_back_if(|last| last.kind == Kind::Literal && last.text.ends_with('}'));
    if let Some(before) = brace
        .as_ref()
        .and_then(|last| last.text.strip_suffix('}'))
        .filter(|before| !before.is_empty())
    {
        code.push_back(Token::new(Kind::Literal, before));
        code.push_back(Token::new(Kind::ForcedNewline, "\n"));
    }
    let literals = code.iter().filter(|token| token.kind == Kind::Literal);
    let indent = literals
        .filter_map(|token| token.text.find(|sign| sign != ' '))
        .min()
        .unwrap_or(0);
    found.push(Token::new(Kind::ForcedNewline, "\n"));
    for mut token in code {
        if token.kind == Kind::Literal && token.text.len() > indent {
            token.text.drain(..indent);
        }
        found.push(token);
    }
    found.push(if brace.is_some() {
        Token::new(Kind::Literal, "}")
    } else {
        Token::new(Kind::ForcedNewline, "\n")
    });
}
