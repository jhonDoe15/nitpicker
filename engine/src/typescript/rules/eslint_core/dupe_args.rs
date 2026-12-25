//! `no-dupe-args`: a function declaration or expression that declares a parameter name twice. Only a sloppy-mode
//! script with plain parameters parses with one; everywhere else the parser already refuses the file.
use super::Context;
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::text::is_line_break;
use oxc_syntax::identifier::is_white_space_single_line;

const RULE: &str = "eslint/no-dupe-args";

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if super::options(context, RULE).is_none() {
        return;
    }
    let text = context.file.text;
    let mut found = Vec::new();
    let functions = view
        .program()
        .subtree()
        .filter(|node| node.is("FunctionDeclaration") || node.is("FunctionExpression"));
    for node in functions {
        let Some(body) = node.node("body") else { continue };
        let mut names: Vec<(String, usize)> = Vec::new();
        for param in node.nodes("params") {
            bound_names(
                param,
                &mut |name| match names.iter_mut().find(|(known, _)| *known == name) {
                    Some((_, count)) => *count += 1,
                    None => names.push((name, 1)),
                },
            );
        }
        let duplicated: Vec<String> = names
            .into_iter()
            .filter(|(_, count)| *count >= 2)
            .map(|(name, _)| name)
            .collect();
        if duplicated.is_empty() {
            continue;
        }
        let from = node.node("id").map_or(node.start(), |id| id.end());
        let Some(open) = opening_paren(text, from) else {
            continue;
        };
        let last = node.nodes("params").last().map_or(open + 1, |param| param.end());
        let close = match node.node("returnType") {
            Some(returns) => Some(returns.end()),
            None => token_end_before(text, last, body.start()),
        };
        let Some(close) = close else { continue };
        for name in duplicated {
            found.push((open, close, format!("Duplicate param '{name}'.")));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}

/// Every name a parameter binds, in source order, as the scope manager declares them; `this` declares nothing.
fn bound_names(node: Node, out: &mut dyn FnMut(String)) {
    match node.kind() {
        "Identifier" => {
            if let Some(name) = node.name().filter(|name| name != "this") {
                out(name.into_owned());
            }
        }
        "AssignmentPattern" => node.node("left").into_iter().for_each(|left| bound_names(left, out)),
        "RestElement" => node
            .node("argument")
            .into_iter()
            .for_each(|argument| bound_names(argument, out)),
        "TSParameterProperty" => node
            .node("parameter")
            .into_iter()
            .for_each(|parameter| bound_names(parameter, out)),
        "ArrayPattern" => node
            .list("elements")
            .into_iter()
            .flatten()
            .for_each(|element| bound_names(element, out)),
        "ObjectPattern" => {
            for property in node.nodes("properties") {
                match property.node("value") {
                    Some(value) if property.is("Property") => bound_names(value, out),
                    _ => bound_names(property, out),
                }
            }
        }
        _ => {}
    }
}

/// Where comments and white space end from `at` on, with the white space and line breaks of oxc's lexer and the
/// HTML-like comments of scripts: `<!--` anywhere and `-->` first on a line.
fn past_trivia(text: &str, mut at: usize) -> usize {
    let before = &text[..at];
    let mut line_start = before
        .rfind(is_line_break)
        .map_or(before, |end| &before[end + 1..])
        .chars()
        .all(is_space);
    loop {
        let rest = &text[at..];
        let Some(character) = rest.chars().next() else {
            return at;
        };
        if is_line_break(character) {
            line_start = true;
            at += character.len_utf8();
        } else if is_white_space_single_line(character) {
            at += character.len_utf8();
        } else if rest.starts_with("//") || rest.starts_with("<!--") || (line_start && rest.starts_with("-->")) {
            at += rest.find(is_line_break).unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            let body = &rest[2..];
            let end = body.find("*/").map_or(body.len(), |end| end + 2);
            line_start |= body[..end.min(body.len())].contains(is_line_break);
            at += 2 + end;
        } else {
            return at;
        }
    }
}

fn is_space(character: char) -> bool {
    is_white_space_single_line(character) || is_line_break(character)
}

/// The first `(` token from `from` on: ESLint's opening paren of the parameters, after the name when there is one.
fn opening_paren(text: &str, from: u32) -> Option<u32> {
    let mut at = from as usize;
    loop {
        at = past_trivia(text, at);
        let character = text[at..].chars().next()?;
        if character == '(' {
            return u32::try_from(at).ok();
        }
        at += character.len_utf8();
    }
}

/// The end of the last token before `before`, scanning from `from`, where only punctuation, comments and white
/// space are left before the body: the parameters' closing paren.
fn token_end_before(text: &str, from: u32, before: u32) -> Option<u32> {
    let (mut at, mut last) = (from as usize, None);
    while at < before as usize {
        let skipped = past_trivia(text, at);
        if skipped > at {
            at = skipped;
            continue;
        }
        at += text[at..].chars().next()?.len_utf8();
        last = Some(at);
    }
    last.and_then(|end| u32::try_from(end).ok())
}
