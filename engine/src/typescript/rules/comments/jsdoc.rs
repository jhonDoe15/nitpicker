//! `parseJsdoc` of the JavaScript preset: the problems of a JSDoc block that may hold types only, and whether it
//! carries a `@type` cast.
use super::doc_text::js_trim;
use crate::typescript::rules::urls::values::SPACE;
use crate::typescript::strings::is_space;
use fancy_regex::Regex as Fancy;
use regex::Regex;
use std::fmt::Write as _;
use std::sync::LazyLock;

pub struct Parsed {
    pub problems: Vec<(&'static str, Option<(&'static str, String)>)>,
    pub casts: bool,
    pub tags: Vec<Tag>,
}

/// A tag that fits its grammar: its name, its `{type}` and the name after the type, as `parseJsdoc` keeps them.
pub struct Tag {
    pub tag: String,
    pub kind: Option<String>,
    pub name: Option<String>,
}

struct Grammar {
    typed: Option<bool>,
    name: Option<&'static LazyLock<Regex>>,
    whole: bool,
    usage: &'static str,
}

static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:\[[^\]]*\]|[0-9A-Za-z_$.]+)").expect("pattern"));
static NAME_LIST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^[0-9A-Za-z_$]+(?:{SPACE}*,{SPACE}*[0-9A-Za-z_$]+)*")).expect("pattern"));
static IMPORT_FORM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"^(?:\{{[^}}]*\}}|\*{SPACE}+as{SPACE}+[0-9A-Za-z_$]+){SPACE}+from{SPACE}+(?:'[^']+'|"[^"]+")$"#
    ))
    .expect("pattern")
});
static STRING_LITERAL: LazyLock<Regex> = LazyLock::new(|| Regex::new("'[^']*'|\"[^\"]*\"|`[^`]*`").expect("pattern"));
static STAR_TYPE: LazyLock<Fancy> =
    LazyLock::new(|| Fancy::new(r"(?<![0-9A-Za-z_$.])\*(?![0-9A-Za-z_$.])").expect("pattern"));
static BARE_NULLABLE: LazyLock<Fancy> =
    LazyLock::new(|| Fancy::new(&format!(r"(?:^|[<(,|&:\[{{]){SPACE}*\?{SPACE}*(?=$|[>),|}}\]])")).expect("pattern"));
static PREFIX_NULLABLE: LazyLock<Fancy> = LazyLock::new(|| {
    Fancy::new(&format!(r"(?:^|[<(,|&:\[{{]){SPACE}*\?(?={SPACE}*[0-9A-Za-z_$({{\[<])")).expect("pattern")
});
static SUFFIX_NULLABLE: LazyLock<Fancy> =
    LazyLock::new(|| Fancy::new(&format!(r"[0-9A-Za-z_$>\])]{SPACE}*\?(?={SPACE}*(?:$|[|>]))")).expect("pattern"));
static ANY_WORD: LazyLock<Fancy> = LazyLock::new(|| word("any"));
static NULL_WORD: LazyLock<Fancy> = LazyLock::new(|| word("null"));

pub fn without_strings(kind: &str) -> String {
    STRING_LITERAL.replace_all(kind, "\"\"").into_owned()
}

fn word(name: &str) -> Fancy {
    Fancy::new(&format!(r"(?<![0-9A-Za-z_$.]){name}(?![0-9A-Za-z_$])(?!{SPACE}*\??:)")).expect("pattern")
}

fn grammar(tag: &str) -> Option<Grammar> {
    let required = |usage| Grammar {
        typed: Some(true),
        name: None,
        whole: false,
        usage,
    };
    let named = |usage| Grammar {
        typed: Some(true),
        name: Some(&NAME),
        whole: false,
        usage,
    };
    Some(match tag {
        "param" => named("@param {Type} name"),
        "property" => named("@property {Type} name"),
        "prop" => named("@prop {Type} name"),
        "typedef" => named("@typedef {Type} Name"),
        "returns" => required("@returns {Type}"),
        "return" => required("@return {Type}"),
        "type" => required("@type {Type}"),
        "satisfies" => required("@satisfies {Type}"),
        "extends" => required("@extends {Type}"),
        "augments" => required("@augments {Type}"),
        "this" => required("@this {Type}"),
        "callback" => Grammar {
            typed: None,
            name: Some(&NAME),
            whole: false,
            usage: "@callback Name",
        },
        "template" => Grammar {
            typed: Some(false),
            name: Some(&NAME_LIST),
            whole: false,
            usage: "@template T",
        },
        "import" => Grammar {
            typed: None,
            name: None,
            whole: true,
            usage: "@import {Name} from 'module'",
        },
        "overload" => Grammar {
            typed: None,
            name: None,
            whole: false,
            usage: "@overload",
        },
        _ => return None,
    })
}

/// `/^\s*\*?\s?/` taken off a line of the comment.
fn cleaned(line: &str) -> &str {
    let line = line.trim_start_matches(is_space);
    let line = line.strip_prefix('*').unwrap_or(line);
    line.strip_prefix(is_space).unwrap_or(line)
}

/// `/^\s*@(\w+)/`: the tag a line opens, and the line without it.
fn tag_line(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start_matches(is_space).strip_prefix('@')?;
    let length = rest
        .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .unwrap_or(rest.len());
    (length > 0).then(|| (&rest[..length], &rest[length..]))
}

pub fn take_type(text: &str) -> Option<(String, String)> {
    if !text.starts_with('{') {
        return None;
    }
    let mut depth = 0;
    for (index, character) in text.char_indices() {
        depth += match character {
            '{' => 1,
            '}' => -1,
            _ => 0,
        };
        if depth == 0 {
            return Some((
                js_trim(&text[1..index]).to_string(),
                js_trim(&text[index + 1..]).to_string(),
            ));
        }
    }
    None
}

/// The tag's type and name when it parses, and whether text follows them; `None` when the body does not fit.
fn parse_body(grammar: &Grammar, body: &str) -> Option<(Option<String>, Option<String>, bool)> {
    let text = js_trim(body);
    if grammar.whole {
        return IMPORT_FORM.is_match(text).then_some((None, None, false));
    }
    let typed = take_type(text);
    if typed.is_none() && grammar.typed == Some(true) {
        return None;
    }
    let (kind, after) = match typed {
        Some((kind, rest)) => (Some(kind), rest),
        None => (None, text.to_string()),
    };
    let Some(pattern) = grammar.name else {
        let prose = !after.is_empty();
        return Some((kind, None, prose));
    };
    let name = pattern.find(&after)?;
    Some((
        kind,
        Some(js_trim(name.as_str()).to_string()),
        !js_trim(&after[name.end()..]).is_empty(),
    ))
}

fn mentions_any(kind: &str) -> bool {
    let text = without_strings(kind);
    ANY_WORD.is_match(&text).unwrap_or(false)
        || STAR_TYPE.is_match(&text).unwrap_or(false)
        || BARE_NULLABLE.is_match(&text).unwrap_or(false)
}

fn mentions_null(kind: &str) -> bool {
    let text = without_strings(kind);
    NULL_WORD.is_match(&text).unwrap_or(false)
        || PREFIX_NULLABLE.is_match(&text).unwrap_or(false)
        || SUFFIX_NULLABLE.is_match(&text).unwrap_or(false)
}

fn push(
    problems: &mut Vec<(&'static str, Option<(&'static str, String)>)>,
    problem: (&'static str, Option<(&'static str, String)>),
) {
    if !problems.contains(&problem) {
        problems.push(problem);
    }
}

pub fn parse(value: &str) -> Parsed {
    let mut leading = String::new();
    let mut tagged: Vec<(String, String)> = Vec::new();
    for line in value.split('\n') {
        let line = cleaned(line);
        match tag_line(line) {
            Some((tag, rest)) => tagged.push((tag.to_string(), format!("{rest}\n"))),
            None => match tagged.last_mut() {
                Some((_, text)) => {
                    let _ = writeln!(text, "{line}");
                }
                None => {
                    let _ = writeln!(leading, "{line}");
                }
            },
        }
    }
    let mut problems = Vec::new();
    if !js_trim(&leading).is_empty() {
        push(&mut problems, ("jsdocProse", None));
    }
    let mut casts = false;
    let mut tags = Vec::new();
    for (tag, text) in &tagged {
        let Some(grammar) = grammar(tag) else {
            push(&mut problems, ("jsdocUnsupportedTag", Some(("tag", tag.clone()))));
            continue;
        };
        let Some((kind, name, prose)) = parse_body(&grammar, text) else {
            push(
                &mut problems,
                ("jsdocMalformed", Some(("usage", grammar.usage.to_string()))),
            );
            continue;
        };
        if prose {
            push(&mut problems, ("jsdocProse", None));
        }
        if let Some(kind) = &kind {
            if mentions_any(kind) {
                push(&mut problems, ("jsdocAnyType", None));
            }
            if mentions_null(kind) {
                push(&mut problems, ("jsdocNullType", None));
            }
        }
        casts |= tag == "type" && kind.as_deref() != Some("const");
        tags.push(Tag {
            tag: tag.clone(),
            kind,
            name,
        });
    }
    Parsed { problems, casts, tags }
}

/// `withJsdoc` of the JavaScript preset: the spans of the JSDoc blocks with a tag `select` picks.
pub fn tagged_blocks(file: &crate::typescript::ParsedFile, select: impl Fn(&Tag) -> bool) -> Vec<(u32, u32)> {
    let mut found = Vec::new();
    for comment in file.program.comments.iter().filter(|comment| comment.is_block()) {
        let span = comment.content_span();
        let value = file.slice(span.start, span.end);
        if value.starts_with('*') && parse(value).tags.iter().any(&select) {
            found.push((comment.span.start, comment.span.end));
        }
    }
    found
}
