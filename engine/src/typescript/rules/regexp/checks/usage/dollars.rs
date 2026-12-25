//! no-useless-dollar-replacements: a `$n` or `$<name>` in the replacement string of `String#replace` or
//! `String#replaceAll` that names a capturing group the pattern does not have. The replacement is read token by token
//! as the plugin's own string-literal tokenizer reads its source.
use super::super::super::ast::{Kind, Pattern, parse};
use super::super::super::source::values::{dereference, is_regex_literal, plugin_static, regex_parts, string_literal};
use super::super::super::usage::types::Tracker;
use super::super::super::{MAX_NESTING, huge_count, nesting};
use super::{DOLLARS, Span, known_method};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::static_value::coerce::{primitive, string_of};
use crate::typescript::rules::support::static_value::{Js, static_value};
use crate::typescript::rules::support::view::{Node, Value, View};

/// A token of the literal: the UTF-16 units of its value and its byte range in the file.
struct Token {
    value: Vec<u16>,
    start: u32,
    end: u32,
}

fn unit(character: char) -> Vec<u16> {
    character.encode_utf16(&mut [0; 2]).to_vec()
}

/// `parseStringLiteral(...).tokens`, without the empty ones; `None` where the tokenizer throws.
fn tokens(text: &str, literal: Node) -> Option<Vec<Token>> {
    let (from, to) = (literal.start() as usize, literal.end() as usize);
    let quote = text[from..].chars().next()?;
    let characters: Vec<(usize, char)> = text[from + quote.len_utf8()..to]
        .char_indices()
        .map(|(at, character)| (from + quote.len_utf8() + at, character))
        .collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < characters.len() {
        let (start, character) = characters[index];
        index += 1;
        if character == quote {
            break;
        }
        let value = match character {
            '\\' => escape(&characters, &mut index)?,
            '\r' | '\n' | '\u{2028}' | '\u{2029}' => return None,
            other => unit(other),
        };
        let end = characters.get(index).map_or(to, |(at, _)| *at);
        if !value.is_empty() {
            found.push(Token {
                value,
                start: start as u32,
                end: end as u32,
            });
        }
    }
    Some(found)
}

fn hex(characters: &[(usize, char)], index: &mut usize, length: usize) -> Option<u32> {
    let mut total: u32 = 0;
    for _ in 0..length {
        let (_, character) = *characters.get(*index)?;
        *index += 1;
        total = total.checked_mul(16)?.checked_add(character.to_digit(16)?)?;
    }
    Some(total)
}

fn code_point(code: u32) -> Vec<u16> {
    match char::from_u32(code) {
        Some(character) => unit(character),
        None => vec![code as u16],
    }
}

fn escape(characters: &[(usize, char)], index: &mut usize) -> Option<Vec<u16>> {
    let (_, character) = *characters.get(*index)?;
    *index += 1;
    let next = |at: usize| characters.get(at).map(|(_, character)| *character);
    Some(match character {
        'n' => unit('\n'),
        'r' => unit('\r'),
        't' => unit('\t'),
        'b' => unit('\u{8}'),
        'v' => unit('\u{b}'),
        'f' => unit('\u{c}'),
        '\r' | '\n' => {
            if character == '\r' && next(*index) == Some('\n') {
                *index += 1;
            }
            Vec::new()
        }
        'x' => code_point(hex(characters, index, 2)?),
        'u' if next(*index) == Some('{') => {
            *index += 1;
            let close = (*index..characters.len()).find(|at| characters[*at].1 == '}')?;
            let code = hex(characters, index, close - *index)?;
            *index += 1;
            if code > 0x10ffff {
                return None;
            }
            code_point(code)
        }
        'u' => code_point(hex(characters, index, 4)?),
        '0'..='7' => {
            let mut digits: String = std::iter::once(character)
                .chain((0..2).map_while(|offset| next(*index + offset).filter(|digit| ('0'..='7').contains(digit))))
                .collect();
            if u32::from_str_radix(&digits, 8).ok()? > 255 {
                digits.pop();
            }
            *index += digits.len() - 1;
            code_point(u32::from_str_radix(&digits, 8).ok()?)
        }
        other => unit(other),
    })
}

/// A `$` reference: the group it names, its text and its byte range.
enum Reference {
    Number(u32, String, Span),
    Named(Vec<u16>, Span),
}

/// `baseParseReplacements`, keeping only the references.
fn references(tokens: &[Token]) -> Vec<Reference> {
    let is = |token: Option<&Token>, text: &str| {
        token.is_some_and(|token| token.value.iter().copied().eq(text.encode_utf16()))
    };
    let digit = |token: &Token| {
        (token.value.len() == 1 && (u16::from(b'0')..=u16::from(b'9')).contains(&token.value[0]))
            .then(|| u32::from(token.value[0] - u16::from(b'0')))
    };
    let mut found = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let dollar = &tokens[index];
        index += 1;
        if !is(Some(dollar), "$") || index >= tokens.len() {
            continue;
        }
        let next = &tokens[index];
        if ["$", "&", "`", "'"].iter().any(|kind| is(Some(next), kind)) {
            index += 1;
            continue;
        }
        if let Some(first) = digit(next) {
            if first != 0 {
                found.push(Reference::Number(first, first.to_string(), (dollar.start, next.end)));
                index += 1;
                continue;
            }
            if let Some(second) = tokens.get(index + 1).and_then(digit).filter(|second| *second != 0) {
                found.push(Reference::Number(
                    second,
                    format!("0{second}"),
                    (dollar.start, tokens[index + 1].end),
                ));
                index += 2;
                continue;
            }
        } else if is(Some(next), "<")
            && let Some(close) = (index + 1..tokens.len()).find(|at| is(tokens.get(*at), ">"))
        {
            let name: Vec<u16> = tokens[index + 1..close]
                .iter()
                .flat_map(|token| token.value.iter().copied())
                .collect();
            found.push(Reference::Named(name, (dollar.start, tokens[close].end)));
            index = close + 1;
            continue;
        }
    }
    found
}

/// `getRegExpNodeFromExpression`: the pattern a literal writes or a value holds; `Err` where the engine and regexpp
/// may part ways.
fn pattern_of(scopes: &Scopes, node: Node) -> Result<Option<Pattern>, ()> {
    let (source, flags) = if is_regex_literal(node) {
        let Value::Node(at) = node.get("regex") else {
            return Ok(None);
        };
        let regex = node.view.at(at);
        (
            regex.text("pattern").ok_or(())?.into_owned(),
            regex.text("flags").ok_or(())?.into_owned(),
        )
    } else if node.is("Literal") {
        return Ok(None);
    } else if let Some(constructed) = constructed(scopes, dereferenced(scopes, node)) {
        let Some((source, flags)) = constructed? else {
            return Ok(None);
        };
        if runtime_dependent(&source) {
            return Err(());
        }
        return match parse(&source, flags.contains('u'), flags.contains('v')) {
            Some(pattern) if nesting(&source, flags.contains('v')) <= MAX_NESTING && !node.view.halves.any(&source) => {
                Ok(Some(pattern))
            }
            _ => Err(()),
        };
    } else {
        let Some(Js::Regex(raw)) = plugin_static(scopes, node) else {
            return Ok(None);
        };
        let (source, flags) = regex_parts(&raw).ok_or(())?;
        if runtime_dependent(source) {
            return Err(());
        }
        (source.to_string(), flags.to_string())
    };
    if nesting(&source, flags.contains('v')) > MAX_NESTING || node.view.halves.any(&source) {
        return Err(());
    }
    match parse(&source, flags.contains('u'), flags.contains('v')) {
        Some(pattern) => Ok(Some(pattern)),
        None if huge_count(&source) => Err(()),
        None => Ok(None),
    }
}

/// Whether the pattern may use syntax that only newer JavaScript runtimes build a `RegExp` from: modifier groups such
/// as `(?i:a)` and group names used twice. Where the plugin builds the value at run time, whether it finds one depends
/// on the runtime, so the engine leaves such files to ESLint.
fn runtime_dependent(source: &str) -> bool {
    let mut names: Vec<&str> = Vec::new();
    for (at, _) in source.match_indices("(?") {
        let rest = &source[at + 2..];
        let modifier = rest
            .bytes()
            .take_while(|byte| byte.is_ascii_alphabetic() || *byte == b'-')
            .count();
        if modifier > 0 && rest.as_bytes().get(modifier) == Some(&b':') {
            return true;
        }
        if let Some(name) = rest.strip_prefix('<').filter(|name| !name.starts_with(['=', '!'])) {
            let name = &name[..name.find('>').unwrap_or(name.len())];
            if names.contains(&name) {
                return true;
            }
            names.push(name);
        }
    }
    false
}

/// The expression a constant names, as the plugin's `getStaticValue` follows it.
fn dereferenced<'v>(scopes: &Scopes<'_, 'v>, mut node: Node<'v>) -> Node<'v> {
    while node.is("Identifier") {
        let next = dereference(scopes, node);
        if next == node {
            break;
        }
        node = next;
    }
    node
}

/// `new RegExp(pattern, flags)` or `RegExp(...)` of the global, as eslint-utils builds it: `None` for any other
/// expression, `Ok(None)` when an argument has no static value, `Err` where building it throws or the engine can't
/// follow it.
fn constructed(scopes: &Scopes, node: Node) -> Option<Result<Option<(String, String)>, ()>> {
    let callee = node
        .node("callee")
        .filter(|_| matches!(node.kind(), "NewExpression" | "CallExpression"))?;
    if !callee.is("Identifier") || callee.name().as_deref() != Some("RegExp") || scopes.declared_named(callee).is_some()
    {
        return None;
    }
    let arguments = node.nodes("arguments");
    if arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return Some(Err(()));
    }
    let mut values = Vec::new();
    for argument in arguments.iter().take(2) {
        match static_value(scopes, *argument) {
            Some(value) => values.push(value),
            None => return Some(Ok(None)),
        }
    }
    let text = |value: &Js| string_of(&primitive(value)?);
    let (source, own) = match values.first() {
        None | Some(Js::Undefined) => (String::new(), String::new()),
        Some(Js::Regex(raw)) => match regex_parts(raw) {
            Some((source, flags)) => (source.to_string(), flags.to_string()),
            None => return Some(Err(())),
        },
        Some(value) => match text(value) {
            Some(source) => (source, String::new()),
            None => return Some(Err(())),
        },
    };
    let flags = match values.get(1) {
        None | Some(Js::Undefined) => own,
        Some(value) => match text(value) {
            Some(flags) => flags,
            None => return Some(Err(())),
        },
    };
    let mut seen = String::new();
    for flag in flags.chars() {
        if !"dgimsuvy".contains(flag) || seen.contains(flag) {
            return Some(Err(()));
        }
        seen.push(flag);
    }
    if seen.contains('u') && seen.contains('v') {
        return Some(Err(()));
    }
    Some(Ok(Some((source, flags))))
}

/// Runs the rule on every call; false when the file goes back to ESLint.
pub fn check<'v>(
    text: &str,
    scopes: &Scopes<'_, 'v>,
    tracker: &Tracker<'_, '_, 'v>,
    view: &'v View,
    reports: &mut Vec<(&'static str, Span, String)>,
) -> bool {
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some((object, _)) = known_method(call, &[("replace", 2), ("replaceAll", 2)]) else {
            continue;
        };
        let arguments = call.nodes("arguments");
        let replacement = arguments[1];
        if string_literal(replacement).is_none() {
            continue;
        }
        let pattern = match pattern_of(scopes, arguments[0]) {
            Ok(Some(pattern)) => pattern,
            Ok(None) => continue,
            Err(()) => return false,
        };
        if !tracker.is_string(object) {
            continue;
        }
        let groups: Vec<&super::super::super::ast::Node> = pattern
            .nodes
            .iter()
            .filter(|node| node.kind == Kind::CapturingGroup)
            .collect();
        let names: Vec<&str> = groups.iter().filter_map(|group| group.name.as_deref()).collect();
        let Some(tokens) = tokens(text, replacement) else {
            return false;
        };
        for reference in references(&tokens) {
            match reference {
                Reference::Number(number, written, span) if (groups.len() as u32) < number => {
                    let message = if groups.is_empty() {
                        format!(
                            "'${written}' replacement will insert '${written}' because capturing group is not found. Use '$$' if you want to escape '$'."
                        )
                    } else {
                        format!(
                            "'${written}' replacement will insert '${written}' because there are less than {number} capturing groups. Use '$$' if you want to escape '$'."
                        )
                    };
                    reports.push((DOLLARS, span, message));
                }
                Reference::Named(name, span) => {
                    let Ok(name) = String::from_utf16(&name) else {
                        return false;
                    };
                    if names.contains(&name.as_str()) {
                        continue;
                    }
                    let message = if names.is_empty() {
                        format!(
                            "'$<{name}>' replacement will insert '$<{name}>' because named capturing group is not found. Use '$$' if you want to escape '$'."
                        )
                    } else {
                        format!(
                            "'$<{name}>' replacement will be ignored because the named capturing group is not found. Use '$$' if you want to escape '$'."
                        )
                    };
                    reports.push((DOLLARS, span, message));
                }
                Reference::Number(..) => {}
            }
        }
    }
    true
}
