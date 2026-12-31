//! A value turned into a `LIKE` pattern or a regular expression by a chain of `replace` calls that leave the
//! metacharacters of the target as they are.
use crate::java::review::source::{At, MemberCall, Source, Span, is_dot};
use crate::java::review::{Row, row};
use crate::java::tokens::Kind;
use regex::Regex;
use rustc_hash::FxHashMap;
use serde_json::json;
use std::sync::OnceLock;

struct Link<'a> {
    call: MemberCall<'a>,
    /// The text that the call puts in, empty when it is not a plain string.
    replacement: String,
    /// Where the object of the call starts.
    start: At,
}

fn patterns() -> &'static [Regex; 2] {
    static PATTERNS: OnceLock<[Regex; 2]> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [r"^\\+[%_]$|\$\{?[0-9]|\\\$", "(?i)escape|quote"].map(|pattern| Regex::new(pattern).expect("pattern"))
    })
}

fn is_regex_text(text: &str) -> bool {
    matches!(
        text,
        ".*" | ".+" | "." | ".?" | "(.*)" | "(.+)" | "[^/]*" | "[^/]+" | "[^/]" | "([^/]*)" | "([^/]+)" | r"[\s\S]*"
    )
}

/// Where the object of a call starts, back over the calls and members it is made of.
fn receiver_start(source: &Source, dot: At) -> At {
    let (mut start, mut index) = (dot, dot - 1);
    while let Some(token) = source.token(index) {
        let pair = source.partner(index);
        if matches!(token.text, ")" | "]") && pair >= 0 && pair < index {
            start = pair;
            index = pair - 1;
            continue;
        }
        if !matches!(token.kind, Kind::Identifier | Kind::String | Kind::Number) || token.text == "return" {
            break;
        }
        start = index;
        if !is_dot(source.text(index - 1)) {
            break;
        }
        index -= 2;
    }
    start
}

fn links<'a>(source: &Source<'a>) -> Vec<Link<'a>> {
    source
        .member_calls(&["replace", "replaceAll", "replaceFirst"])
        .into_iter()
        .filter(|call| call.arguments.len() == 2)
        .map(|call| {
            let replacement = source
                .only(call.arguments[1])
                .and_then(|token| source.string_value(token));
            Link {
                replacement: replacement.unwrap_or_default().into_owned(),
                start: receiver_start(source, call.dot),
                call,
            }
        })
        .collect()
}

fn kind_of(replacements: &[&str]) -> Option<&'static str> {
    let likes = replacements.iter().filter(|text| matches!(**text, "%" | "_")).count();
    if likes >= 2 && replacements.contains(&"%") {
        return Some("like");
    }
    replacements.iter().any(|text| is_regex_text(text)).then_some("regex")
}

fn is_regex_call(source: &Source, open: At) -> bool {
    source.text(open) == "(" && matches!(source.text(open - 1), "compile" | "Regex" | "matches" | "toRegex")
}

fn calls_to_regex(source: &Source, dot: At) -> bool {
    source.text(dot) == "." && source.text(dot + 1) == "toRegex"
}

/// Whether the result of a chain is used as a regular expression, there or by the name it is assigned to.
fn reaches_regex(source: &Source, link: &Link) -> bool {
    let first = link.start;
    if is_regex_call(source, source.opener(first)) || calls_to_regex(source, link.call.close + 1) {
        return true;
    }
    if source.text(first - 1) != "=" || !source.is_name(first - 2) {
        return false;
    }
    let name = source.text(first - 2);
    let scope = source
        .frame_at(first)
        .map_or(Span::new(0, source.len()), |frame| source.frames[frame].body);
    (scope.from.max(link.call.close + 1)..scope.to).any(|index| {
        source.text(index) == name && (is_regex_call(source, source.opener(index)) || calls_to_regex(source, index + 1))
    })
}

pub fn rows(display: &str, source: &Source) -> Vec<Row> {
    let links = links(source);
    let ending: FxHashMap<At, usize> = links
        .iter()
        .enumerate()
        .map(|(place, link)| (link.call.close, place))
        .collect();
    let mut found = Vec::new();
    for (place, top) in links.iter().enumerate() {
        if links.iter().any(|link| top.call.close == link.call.dot - 1) {
            continue;
        }
        let mut chain = vec![place];
        while let Some(before) = ending.get(&(links[chain[chain.len() - 1]].call.dot - 1)) {
            chain.push(*before);
        }
        let replacements: Vec<&str> = chain.iter().map(|place| links[*place].replacement.as_str()).collect();
        let Some(kind) = kind_of(&replacements).filter(|_| chain.len() >= 2) else {
            continue;
        };
        let first = &links[chain[chain.len() - 1]];
        let root = Span::new(first.start, first.call.dot);
        let words = source.slice(root);
        let [escaping, escape_name] = patterns();
        let escaped = replacements.iter().any(|text| escaping.is_match(text))
            || words.iter().any(|token| escape_name.is_match(token.text));
        let constant = !words.is_empty()
            && words
                .iter()
                .all(|token| token.kind == Kind::String || token.text == "+");
        if escaped || constant || !(kind == "like" || reaches_regex(source, top)) {
            continue;
        }
        let method = source.frame_at(top.call.open).map(|frame| source.frames[frame].name);
        found.push(row(
            display,
            source.line(top.call.open - 1),
            json!({ "name": source.joined(root), "kind": kind, "method": method }),
        ));
    }
    found
}
