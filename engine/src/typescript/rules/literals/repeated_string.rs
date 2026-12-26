//! `no-repeated-string-literal`: the third and later use of the same string in one file, outside keys, module
//! names, discriminants, translations, class names and other places where text belongs inline.
use super::contexts::{is_discriminant_comparison, is_discriminant_list, is_equality, is_rule_severity, other_side};
use super::exemptions::{DISCRIMINANT_KEYS, MAXIMUM_USES, MINIMUM_LENGTH, TRANSLATION_CALLS, is_idiomatic_text};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::name_or_empty;
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashMap;
use std::fmt::Write as _;

const RULE: &str = "no-repeated-string-literal";
const SHOWN_LENGTH: usize = 30;
const MODULE_MOCKS: [&str; 6] = ["mock", "doMock", "unmock", "requireActual", "importActual", "resolve"];
const MOCK_OBJECTS: [&str; 3] = ["vi", "jest", "require"];
const EVENT_CALLS: [&str; 8] = [
    "on",
    "once",
    "off",
    "addListener",
    "removeListener",
    "emit",
    "addEventListener",
    "removeEventListener",
];
const CLASS_HELPERS: [&str; 4] = ["cn", "clsx", "classnames", "twMerge"];
const CLASS_ATTRIBUTES: [&str; 2] = ["className", "class"];
const KEYED: [&str; 4] = [
    "Property",
    "PropertyDefinition",
    "MethodDefinition",
    "TSPropertySignature",
];
const PARENT_TYPES: [&str; 11] = [
    "ImportDeclaration",
    "ExportAllDeclaration",
    "ExportNamedDeclaration",
    "ImportAttribute",
    "ExpressionStatement",
    "JSXAttribute",
    "SwitchCase",
    "TSModuleDeclaration",
    "TSExternalModuleReference",
    "TSImportType",
    "TSLiteralType",
];

fn first_argument(call: Node) -> Option<Node> {
    call.list("arguments").first().copied().flatten()
}

fn translation_name(call: Node) -> String {
    let Some(callee) = call.node("callee") else {
        return String::new();
    };
    let named = if callee.is("MemberExpression") && !callee.flag("computed") {
        callee.node("property")
    } else {
        Some(callee)
    };
    named
        .filter(|named| named.is("Identifier"))
        .map_or_default(|named| name_or_empty(Some(named)))
}

fn is_key_of(node: Node, parent: Node) -> bool {
    KEYED.contains(&parent.kind()) && parent.node("key") == Some(node) && !parent.flag("computed")
}

fn is_discriminant_value(node: Node, parent: Node) -> bool {
    parent.is("Property")
        && parent.node("value") == Some(node)
        && !parent.flag("computed")
        && parent
            .node("key")
            .is_some_and(|key| key.is("Identifier") && DISCRIMINANT_KEYS.contains(&name_or_empty(Some(key)).as_str()))
}

fn is_called_with_first(node: Node, parent: Node, names: &[&str]) -> bool {
    parent.is("CallExpression")
        && first_argument(parent) == Some(node)
        && names.contains(&translation_name(parent).as_str())
}

fn is_mock_callee(call: Node) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    callee
        .node("object")
        .is_some_and(|object| object.is("Identifier") && MOCK_OBJECTS.contains(&name_or_empty(Some(object)).as_str()))
        && MODULE_MOCKS.contains(&name_or_empty(callee.node("property")).as_str())
}

fn is_module_specifier(node: Node, parent: Node) -> bool {
    let loader = || {
        parent.node("callee").is_some_and(|callee| {
            callee.is("Identifier") && matches!(name_or_empty(Some(callee)).as_str(), "require" | "import")
        })
    };
    parent.is("ImportExpression")
        || (parent.is("CallExpression") && first_argument(parent) == Some(node) && (loader() || is_mock_callee(parent)))
}

fn is_named_declaration(node: Node, parent: Node) -> bool {
    let constant = parent
        .parent()
        .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    (parent.is("VariableDeclarator") && parent.node("init") == Some(node) && constant)
        || (parent.is("TSEnumMember") && (parent.node("initializer") == Some(node) || parent.node("id") == Some(node)))
}

fn is_typeof_operand(node: Node, parent: Node) -> bool {
    parent.is("BinaryExpression")
        && is_equality(parent)
        && other_side(node, parent)
            .is_some_and(|other| other.is("UnaryExpression") && other.text("operator").as_deref() == Some("typeof"))
}

fn is_style_or_decorator(ancestor: Node) -> bool {
    ancestor.is("Decorator")
        || (ancestor.is("JSXAttribute") && CLASS_ATTRIBUTES.contains(&name_or_empty(ancestor.node("name")).as_str()))
        || (ancestor.is("CallExpression") && CLASS_HELPERS.contains(&translation_name(ancestor).as_str()))
}

fn is_exempt(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    PARENT_TYPES.contains(&parent.kind())
        || (parent.is("MemberExpression") && parent.flag("computed") && parent.node("property") == Some(node))
        || node.ancestors().any(is_style_or_decorator)
        || is_key_of(node, parent)
        || is_typeof_operand(node, parent)
        || is_discriminant_value(node, parent)
        || is_discriminant_comparison(node, parent)
        || is_discriminant_list(parent)
        || is_rule_severity(node, parent)
        || is_called_with_first(node, parent, &TRANSLATION_CALLS)
        || is_module_specifier(node, parent)
        || is_called_with_first(node, parent, &EVENT_CALLS)
        || (parent.is("BinaryExpression")
            && parent.text("operator").as_deref() == Some("in")
            && parent.node("left") == Some(node))
        || is_named_declaration(node, parent)
}

/// The string a literal or a plain template holds, as UTF-16.
fn counted_text(node: Node) -> Option<Vec<u16>> {
    if node.is("Literal") {
        let plain = !node.has("bigint") && !node.has("regex");
        return plain.then(|| node.view.utf16(node.get("value"))).flatten();
    }
    let parent_tagged = node
        .parent()
        .is_some_and(|parent| parent.is("TaggedTemplateExpression"));
    let quasis = node.nodes("quasis");
    if !node.is("TemplateLiteral") || quasis.len() != 1 || parent_tagged {
        return None;
    }
    match quasis[0].get("value") {
        Value::Node(index) => node.view.utf16(node.view.at(index).get("cooked")),
        _ => None,
    }
}

fn is_countable(node: Node, text: &[u16]) -> bool {
    let decoded = String::from_utf16_lossy(text);
    text.len() >= MINIMUM_LENGTH
        && decoded.chars().any(|character| character.is_ascii_alphanumeric())
        && !is_idiomatic_text(&decoded)
        && !is_exempt(node)
}

/// `\s` of a JavaScript pattern: every white space character is one UTF-16 unit.
fn is_space(unit: u16) -> bool {
    matches!(
        unit,
        0x09..=0x0d | 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff
    )
}

/// `JSON.stringify` of UTF-16 text, lone surrogates escaped.
fn json_quoted(units: &[u16]) -> String {
    let mut quoted = String::from("\"");
    for decoded in char::decode_utf16(units.iter().copied()) {
        match decoded {
            Ok('"') => quoted.push_str("\\\""),
            Ok('\\') => quoted.push_str("\\\\"),
            Ok('\u{8}') => quoted.push_str("\\b"),
            Ok('\u{c}') => quoted.push_str("\\f"),
            Ok('\n') => quoted.push_str("\\n"),
            Ok('\r') => quoted.push_str("\\r"),
            Ok('\t') => quoted.push_str("\\t"),
            Ok(control) if (control as u32) < 0x20 => {
                let _ = write!(quoted, "\\u{:04x}", control as u32);
            }
            Ok(other) => quoted.push(other),
            Err(lone) => {
                let _ = write!(quoted, "\\u{:04x}", lone.unpaired_surrogate());
            }
        }
    }
    quoted.push('"');
    quoted
}

fn shown(text: &[u16]) -> String {
    let mut flat: Vec<u16> = Vec::with_capacity(text.len());
    for unit in text {
        if !is_space(*unit) {
            flat.push(*unit);
        } else if flat.last() != Some(&0x20) || flat.is_empty() {
            flat.push(0x20);
        }
    }
    let end: Option<usize> = char::decode_utf16(flat.iter().copied())
        .scan(0, |start, point| {
            let at = *start;
            *start += point.map_or(1, char::len_utf16);
            Some(at)
        })
        .nth(SHOWN_LENGTH);
    if let Some(end) = end {
        flat.truncate(end);
        flat.extend("...".encode_utf16());
    }
    json_quoted(&flat)
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut uses: HashMap<Vec<u16>, usize> = HashMap::new();
    let mut found = Vec::new();
    let mut nodes: Vec<Node> = view
        .nodes()
        .filter(|node| node.is("Literal") || node.is("TemplateLiteral"))
        .collect();
    nodes.sort_by_key(Node::start);
    for node in nodes {
        let Some(text) = counted_text(node).filter(|text| is_countable(node, text)) else {
            continue;
        };
        let count = uses.entry(text.clone()).or_insert(0);
        *count += 1;
        if *count > MAXIMUM_USES {
            let message = format!(
                "The string {} is used three times or more in this file. Name it once as a constant (`const NAME = \"...\"`) and use the constant. An exception fits only for text that must stay inline.",
                shown(&text)
            );
            found.push((node.start(), node.end(), message));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
