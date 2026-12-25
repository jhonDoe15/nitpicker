//! `no-literal-string-in-jsx` with its default options, the only ones the preset gives it, and the preset's filters:
//! a report needs a letter once HTML entities are decoded, and none falls inside `<code>`, `<pre>`, `<kbd>` or
//! `<samp>`. Text, a child expression of an element, and the values of the attributes the default include patterns
//! name are checked: any element's `aria-label`, `aria-description`, `aria-details` and `aria-errormessage`, a
//! lowercase tag's `placeholder` and `title`, and `img`'s `alt`.
use super::Run;
use super::checks::{is_letter, text_of};
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::strings::is_space;

pub const RULE: &str = "formatjs/no-literal-string-in-jsx";
const CONTAINER: &str = "JSXExpressionContainer";
const EXPRESSION: &str = "expression";
const LITERAL: &str = "Literal";
const MESSAGE: &str = "Cannot have untranslated text in JSX";
const CODE_ELEMENTS: [&str; 4] = ["code", "pre", "kbd", "samp"];
const MAX_CODE_POINT: u32 = 0x10ffff;

pub fn check(run: &mut Run, view: &View) {
    for node in view.nodes() {
        match node.kind() {
            "JSXAttribute" if is_included(node) => attribute(run, node),
            "JSXText" if node.text("value").is_some_and(|text| !text.chars().all(is_space)) => report(run, node),
            CONTAINER if node.parent().is_some_and(|parent| parent.is("JSXElement")) => {
                if let Some(expression) = node
                    .node(EXPRESSION)
                    .filter(|expression| !expression.is("JSXEmptyExpression"))
                {
                    expression_text(run, expression);
                }
            }
            _ => {}
        }
    }
}

fn attribute(run: &mut Run, node: Node) {
    let Some(value) = node.node("value") else { return };
    if value.is(LITERAL) && value.text("value").is_some_and(|text| !text.is_empty()) {
        report(run, node);
    } else if let Some(expression) = value
        .node(EXPRESSION)
        .filter(|_| value.is(CONTAINER))
        .filter(|expression| !expression.is("JSXEmptyExpression"))
    {
        expression_text(run, expression);
    }
}

/// `checkJSXExpression`: a non-empty string or template, through `+`, conditionals and logical operators.
fn expression_text(run: &mut Run, node: Node) {
    match node.kind() {
        LITERAL if node.text("value").is_some_and(|text| !text.is_empty()) => report(run, node),
        "TemplateLiteral" if templated(node) => report(run, node),
        "BinaryExpression" if node.text("operator").as_deref() == Some("+") => both(run, node, "left", "right"),
        "ConditionalExpression" => both(run, node, "consequent", "alternate"),
        "LogicalExpression" => both(run, node, "left", "right"),
        _ => {}
    }
}

fn both(run: &mut Run, node: Node, first: &str, second: &str) {
    for key in [first, second] {
        if let Some(side) = node.node(key) {
            expression_text(run, side);
        }
    }
}

/// More than one quasi, or one whose raw text is not empty.
fn templated(node: Node) -> bool {
    let quasis = node.nodes("quasis");
    match quasis.as_slice() {
        [quasi] => match quasi.get("value") {
            crate::typescript::rules::support::view::Value::Node(at) => {
                quasi.view.at(at).text("raw").is_some_and(|raw| !raw.is_empty())
            }
            _ => false,
        },
        _ => true,
    }
}

/// `stringifyJsxTagName` of the attribute's element.
fn tag_name(name: Node) -> Option<String> {
    match name.kind() {
        "JSXIdentifier" => Some(name.text("name")?.into_owned()),
        "JSXMemberExpression" => Some(format!(
            "{}.{}",
            tag_name(name.node("object")?)?,
            name.node("property")?.text("name")?
        )),
        "JSXNamespacedName" => Some(format!(
            "{}:{}",
            name.node("namespace")?.text("name")?,
            name.node("name")?.text("name")?
        )),
        _ => None,
    }
}

/// The default include patterns, which picomatch reads as `*` for any tag, `[a-z]*([a-z0-9])` for a lowercase name.
fn is_included(attribute: Node) -> bool {
    let Some(name) = attribute.node("name") else {
        return false;
    };
    let local = if name.is("JSXNamespacedName") {
        name.node("name")
    } else {
        Some(name)
    };
    let Some(prop) = local.and_then(|local| local.text("name")) else {
        return false;
    };
    let tag = attribute
        .parent()
        .and_then(|opening| opening.node("name"))
        .and_then(tag_name)
        .unwrap_or_default();
    let lowercase = tag.chars().next().is_some_and(|first| first.is_ascii_lowercase())
        && tag
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit());
    matches!(
        prop.as_ref(),
        "aria-label" | "aria-description" | "aria-details" | "aria-errormessage"
    ) || (lowercase && matches!(prop.as_ref(), "placeholder" | "title"))
        || (tag == "img" && prop == "alt")
}

/// Reports unless the preset's filters drop the node: no letter in its decoded text, or inside a code sample.
fn report(run: &mut Run, node: Node) {
    if decode_entities(&text_of(run, node)).chars().any(is_letter) && !in_code_sample(node) {
        run.report(RULE, node, MESSAGE);
    }
}

/// `dropCodeSamples`: the nearest element or attribute at or above the node is a `code`, `pre`, `kbd` or `samp` element.
fn in_code_sample(node: Node) -> bool {
    let nearest = std::iter::once(node)
        .chain(node.ancestors())
        .find(|node| node.is("JSXElement") || node.is("JSXAttribute"));
    let name = nearest
        .filter(|element| element.is("JSXElement"))
        .and_then(|element| element.node("openingElement"))
        .and_then(|opening| opening.node("name"));
    name.filter(|name| name.is("JSXIdentifier"))
        .and_then(|name| name.text("name"))
        .is_some_and(|name| CODE_ELEMENTS.contains(&name.as_ref()))
}

/// The symbols the preset's filter decodes by name; any other name stays as written.
fn named_entity(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "nbsp" | "ensp" | "emsp" | "thinsp" => " ",
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "middot" => "·",
        "bull" => "•",
        "mdash" => "—",
        "ndash" => "–",
        "hellip" => "…",
        "laquo" => "«",
        "raquo" => "»",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "times" => "×",
        "divide" => "÷",
        "deg" => "°",
        "plusmn" => "±",
        "euro" => "€",
        "pound" => "£",
        "yen" => "¥",
        "cent" => "¢",
        "sect" => "§",
        "para" => "¶",
        "larr" => "←",
        "rarr" => "→",
        "uarr" => "↑",
        "darr" => "↓",
        _ => return None,
    })
}

/// One match of the filter's `&(?:#(\d+)|#x([\da-f]+)|([a-z][a-z\d]*));` (case-insensitive) at the start of `text`:
/// its length and what it decodes to. A code point past U+10FFFF stays as written; a surrogate decodes to nothing,
/// which holds no letter either way.
fn entity(text: &str) -> Option<(usize, String)> {
    let body = text.strip_prefix('&')?;
    let end = body.find(';')?;
    let inner = &body[..end];
    let length = end + 2;
    let decoded = if let Some(digits) = inner.strip_prefix('#') {
        let (digits, radix) = match digits.strip_prefix(['x', 'X']) {
            Some(hex) if !hex.is_empty() && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) => (hex, 16),
            _ if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) => (digits, 10),
            _ => return None,
        };
        match u32::from_str_radix(digits, radix)
            .ok()
            .filter(|code| *code <= MAX_CODE_POINT)
        {
            Some(code) => char::from_u32(code).map(String::from).unwrap_or_default(),
            None => text[..length].to_string(),
        }
    } else {
        let mut characters = inner.chars();
        let named = characters.next().is_some_and(|first| first.is_ascii_alphabetic())
            && characters.all(|character| character.is_ascii_alphanumeric());
        if !named {
            return None;
        }
        named_entity(inner).map_or_else(|| text[..length].to_string(), str::to_string)
    };
    Some((length, decoded))
}

/// `decodeEntities` of the preset's filters.
pub fn decode_entities(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        decoded.push_str(&rest[..at]);
        rest = &rest[at..];
        match entity(rest) {
            Some((length, text)) => {
                decoded.push_str(&text);
                rest = &rest[length..];
            }
            None => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }
    decoded.push_str(rest);
    decoded
}
