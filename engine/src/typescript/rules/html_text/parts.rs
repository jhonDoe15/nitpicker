//! `html-parts.mts` of the ESLint plugin: the texts and values of a template or a `+` chain, whether its text is
//! HTML markup, and whether a value sits inside a tag or as a whole text run between tags.
use crate::typescript::rules::patterns::syntax::operands_of;
use crate::typescript::rules::support::nodes::callee_name;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::urls::values::{quasi_text, string_value};
use crate::typescript::strings::is_space;
use regex::Regex;
use std::sync::LazyLock;

const TAGS: [&str; 67] = [
    "a",
    "abbr",
    "article",
    "aside",
    "b",
    "blockquote",
    "body",
    "br",
    "button",
    "caption",
    "code",
    "dd",
    "del",
    "div",
    "dl",
    "dt",
    "em",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "i",
    "iframe",
    "img",
    "input",
    "ins",
    "label",
    "li",
    "link",
    "main",
    "mark",
    "meta",
    "nav",
    "ol",
    "option",
    "p",
    "pre",
    "script",
    "section",
    "select",
    "small",
    "span",
    "strong",
    "style",
    "sub",
    "sup",
    "svg",
    "table",
    "tbody",
    "td",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "u",
    "ul",
];
const DIAGNOSTIC_CALLS: [&str; 8] = [
    "invariant",
    "warning",
    "warn",
    "assert",
    "error",
    "log",
    "info",
    "debug",
];

static OPTION_PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"--[0-9A-Za-z_-]+[ =]<[0-9A-Za-z_-]+>").expect("pattern"));

#[derive(Clone)]
pub enum Part<'s> {
    Text(String),
    Value(Node<'s>),
}

pub struct Fragment<'s> {
    pub texts: Vec<String>,
    pub parts: Vec<Part<'s>>,
}

pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

fn is_ascii_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn ends_tag(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_none_or(|character| is_space(character) || character == '>' || character == '/')
}

/// `/(?<![\w)\]])<\/?(?:a|abbr|...)(?=[\s>/]|$)/u`.
fn has_markup(text: &str) -> bool {
    text.match_indices('<').any(|(at, _)| {
        let before = text[..at].chars().next_back();
        if before.is_some_and(|character| is_ascii_word(character) || character == ')' || character == ']') {
            return false;
        }
        let rest = &text[at + 1..];
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        TAGS.iter().any(|tag| rest.strip_prefix(tag).is_some_and(ends_tag))
    })
}

/// `/<[A-Z][\w.]*(?=[\s>/]|$)/u`.
fn has_component_tag(text: &str) -> bool {
    text.match_indices('<').any(|(at, _)| {
        let rest = &text[at + 1..];
        if !rest.starts_with(|character: char| character.is_ascii_uppercase()) {
            return false;
        }
        let name = rest
            .find(|character: char| !(is_ascii_word(character) || character == '.'))
            .unwrap_or(rest.len());
        ends_tag(&rest[name..])
    })
}

/// `isMarkup`.
pub fn is_markup(texts: &[String]) -> bool {
    texts
        .iter()
        .any(|text| has_markup(&OPTION_PLACEHOLDER.replace_all(text, "")))
        && !texts.iter().any(|text| has_component_tag(text))
}

/// `fragmentOf`.
pub fn fragment_of(node: Node) -> Option<Fragment> {
    if node.is("TemplateLiteral") && !node.nodes("expressions").is_empty() {
        let expressions = node.nodes("expressions");
        let texts: Vec<String> = (0..node.list("quasis").len())
            .map(|index| quasi_text(node, index))
            .collect();
        let mut parts = Vec::new();
        for (index, text) in texts.iter().enumerate() {
            parts.push(Part::Text(text.clone()));
            parts.extend(expressions.get(index).copied().map(Part::Value));
        }
        return Some(Fragment { texts, parts });
    }
    if !node.is("BinaryExpression") || node.text("operator").as_deref() != Some("+") {
        return None;
    }
    let operands = operands_of(node, "+");
    let parts: Vec<Part> = operands
        .iter()
        .map(|operand| string_value(Some(*operand)).map_or(Part::Value(*operand), Part::Text))
        .collect();
    let texts: Vec<String> = parts
        .iter()
        .filter_map(|part| {
            if let Part::Text(text) = part {
                Some(text.clone())
            } else {
                None
            }
        })
        .collect();
    let valued = parts.iter().any(|part| matches!(part, Part::Value(_)));
    (!texts.is_empty() && valued).then_some(Fragment { texts, parts })
}

/// `isFragmentTop`.
pub fn is_fragment_top(node: Node) -> bool {
    let Some(holder) = node.parent() else { return true };
    if node.is("TemplateLiteral") {
        return !holder.is("TaggedTemplateExpression");
    }
    !(holder.is("BinaryExpression") && holder.text("operator").as_deref() == Some("+"))
}

/// `isDiagnosticText`.
pub fn is_diagnostic_text(node: Node) -> bool {
    let Some(holder) = node.parent() else { return false };
    if holder.is("ThrowStatement") {
        return true;
    }
    if !holder.is("NewExpression") && !holder.is("CallExpression") {
        return false;
    }
    let name = holder.node("callee").and_then(callee_name).unwrap_or_default();
    holder.nodes("arguments").contains(&node) && (name.ends_with("Error") || DIAGNOSTIC_CALLS.contains(&name.as_str()))
}
