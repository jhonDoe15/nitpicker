//! An ESTree node as a term, its unmodeled parts kept as source text.
use super::purity::{is_pure_method, is_pure_operator};
use super::{Term, json_units};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::support::numbers::js_number;
use std::borrow::Cow;

const TRANSPARENT: [&str; 5] = [
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "TSInstantiationExpression",
];
const COMPOSITES: [&str; 11] = [
    "UnaryExpression",
    "BinaryExpression",
    "LogicalExpression",
    "ConditionalExpression",
    "MemberExpression",
    "CallExpression",
    "BlockStatement",
    "IfStatement",
    "ReturnStatement",
    "ThrowStatement",
    "ExpressionStatement",
];
const LOOSE: [&str; 3] = ["SequenceExpression", "AssignmentExpression", "YieldExpression"];

pub fn is_transparent(node: Node) -> bool {
    TRANSPARENT.contains(&node.kind())
}

fn is_modeled(node: Node) -> bool {
    match node.kind() {
        "UnaryExpression" => node.text("operator").as_deref() != Some("delete"),
        "BinaryExpression" => !node.node("left").is_some_and(|left| left.is("PrivateIdentifier")),
        "MemberExpression" => !node.flag("optional") && !node.node("object").is_some_and(|object| object.is("Super")),
        "CallExpression" => !node.flag("optional") && !node.node("callee").is_some_and(|callee| callee.is("Super")),
        "TemplateLiteral" => node.nodes("expressions").is_empty(),
        "Literal" => node.get("regex") == Value::Null,
        _ => true,
    }
}

fn is_composite(node: Node) -> bool {
    COMPOSITES.contains(&node.kind()) && is_modeled(node)
}

pub fn parts(node: Node<'_>) -> Vec<Node<'_>> {
    if is_transparent(node) {
        return node.node("expression").into_iter().collect();
    }
    if !is_composite(node) {
        return Vec::new();
    }
    let fields: &[&str] = match node.kind() {
        "UnaryExpression" | "ReturnStatement" | "ThrowStatement" => &["argument"],
        "BinaryExpression" | "LogicalExpression" => &["left", "right"],
        "ConditionalExpression" | "IfStatement" => &["test", "consequent", "alternate"],
        "MemberExpression" if node.flag("computed") => &["object", "property"],
        "MemberExpression" => &["object"],
        "CallExpression" => return node.node("callee").into_iter().chain(node.nodes("arguments")).collect(),
        "BlockStatement" => return node.nodes("body"),
        _ => &["expression"],
    };
    fields.iter().filter_map(|field| node.node(field)).collect()
}

/// `BigInt(text).toString()` for the digits of a bigint literal, in any base.
fn decimal_bigint(text: &str) -> String {
    let digits: String = text.chars().filter(|character| *character != '_').collect();
    let lower = digits.to_ascii_lowercase();
    let (radix, body) = match lower.get(..2) {
        Some("0x") => (16, &lower[2..]),
        Some("0o") => (8, &lower[2..]),
        Some("0b") => (2, &lower[2..]),
        _ => (10, lower.as_str()),
    };
    let mut decimal: Vec<u32> = vec![0];
    for digit in body.chars().filter_map(|character| character.to_digit(radix)) {
        let mut carry = digit;
        for place in &mut decimal {
            let next = *place * radix + carry;
            *place = next % 10;
            carry = next / 10;
        }
        while carry > 0 {
            decimal.push(carry % 10);
            carry /= 10;
        }
    }
    decimal
        .iter()
        .rev()
        .map(|digit| char::from_digit(*digit, 10).unwrap_or('0'))
        .collect()
}

fn literal_value(node: Node) -> String {
    let view = node.view;
    match node.get("value") {
        text @ Value::Text(..) => return json_units(&view.utf16(text).unwrap_or_default()),
        Value::Number(number) => return js_number(number),
        _ => {}
    }
    if let Some(bigint) = node.text("bigint") {
        return format!("{}n", decimal_bigint(&bigint));
    }
    if node.get("value") == Value::Null {
        return "null".to_string();
    }
    node.text("raw").map_or_default(Cow::into_owned)
}

fn cooked(node: Node) -> Vec<u16> {
    let view = node.view;
    let mut units = Vec::new();
    for quasi in node.nodes("quasis") {
        if let Value::Node(index) = quasi.get("value") {
            units.extend(view.utf16(view.at(index).get("cooked")).unwrap_or_default());
        }
    }
    units
}

fn opaque(node: Node, text: &str) -> Term {
    let kind = node.kind();
    let shape = if kind.ends_with("Declaration") {
        "declaration"
    } else if kind.ends_with("Statement") {
        "statement"
    } else {
        "opaque"
    };
    let mut term = Term::new(shape, Some(text), Vec::new());
    if shape == "opaque" && kind == "ArrowFunctionExpression" {
        term.loose = true;
        term.assignment = true;
    } else if shape == "opaque" && LOOSE.contains(&kind) {
        term.loose = true;
    }
    term
}

fn leaf(node: Node, source: &str) -> Term {
    if !is_modeled(node) {
        return opaque(node, text_of(source, node));
    }
    match node.kind() {
        "Literal" => Term::new("literal", Some(&literal_value(node)), Vec::new()),
        "TemplateLiteral" => Term::new("literal", Some(&json_units(&cooked(node))), Vec::new()),
        "Identifier" => Term::new("name", node.name().as_deref(), Vec::new()),
        "ThisExpression" => Term::new("this", None, Vec::new()),
        "BreakStatement" | "ContinueStatement" => {
            let label = node.node("label").and_then(|label| label.name().map(Cow::into_owned));
            Term::new(
                if node.is("BreakStatement") { "break" } else { "continue" },
                label.as_deref(),
                Vec::new(),
            )
        }
        _ => opaque(node, text_of(source, node)),
    }
}

fn as_block(statement: Term) -> Term {
    if statement.kind == "block" {
        return statement;
    }
    let range = statement.range;
    Term::new("block", None, vec![statement]).placed(range)
}

/// `isTermPart`: a node that `to_term` reads as an operator over its parts, or a type wrapper it looks through.
pub fn is_term_part(node: Node) -> bool {
    is_transparent(node) || is_composite(node)
}

fn composite(node: Node, children: Vec<Term>) -> Term {
    let operator = node.text("operator");
    match node.kind() {
        "UnaryExpression" => Term::new("unary", operator.as_deref(), children),
        "BinaryExpression" => Term::new("binary", operator.as_deref(), children),
        "LogicalExpression" => Term::new("logical", operator.as_deref(), children),
        "ReturnStatement" => Term::new("return", None, children),
        "ThrowStatement" => Term::new("throw", None, children),
        "ExpressionStatement" => Term::new("expression", None, children),
        "ConditionalExpression" => Term::new("conditional", None, children),
        "MemberExpression" if node.flag("computed") => Term::new("index", None, children),
        "MemberExpression" => {
            let property = node.node("property");
            let name = property.and_then(|property| property.name()).unwrap_or_default();
            let private = property.is_some_and(|property| property.is("PrivateIdentifier"));
            Term::new(
                "member",
                Some(&if private { format!("#{name}") } else { name.into_owned() }),
                children,
            )
        }
        "CallExpression" => Term::new("call", None, children),
        "IfStatement" => {
            let children = children
                .into_iter()
                .enumerate()
                .map(|(index, child)| if index == 0 { child } else { as_block(child) })
                .collect();
            Term::new("if", None, children)
        }
        _ => Term::new("block", None, children),
    }
}

pub fn text_of<'s>(source: &'s str, node: Node) -> &'s str {
    source
        .get(node.start() as usize..node.end() as usize)
        .unwrap_or_default()
}

/// The term of one node without its parts: an operator, or a leaf. A transparent wrapper with no expression is opaque.
pub fn shape(node: Node, source: &str) -> Term {
    if is_transparent(node) {
        return opaque(node, text_of(source, node));
    }
    if is_composite(node) {
        composite(node, Vec::new())
    } else {
        leaf(node, source)
    }
}

/// The node `to_term` reads in place of this one: the expression inside its type wrappers.
fn unwrapped(node: Node<'_>) -> Option<Node<'_>> {
    let mut inner = node;
    while is_transparent(inner) {
        inner = inner.node("expression")?;
    }
    Some(inner)
}

fn is_pure_callee(callee: Option<Node>) -> bool {
    let Some(callee) = callee
        .and_then(unwrapped)
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed") && is_modeled(*callee))
    else {
        return false;
    };
    let method = callee
        .node("property")
        .filter(|property| !property.is("PrivateIdentifier"))
        .and_then(|property| property.name());
    let receiver = callee
        .node("object")
        .and_then(unwrapped)
        .filter(|object| object.is("Identifier"))
        .and_then(|object| object.name());
    is_pure_method(receiver.as_deref(), method.as_deref().unwrap_or("#"))
}

/// `is_side_effect_free(&to_term(node, source), false)`, without building the term.
pub fn is_pure_node(node: Node) -> bool {
    let Some(node) = unwrapped(node) else { return false };
    let all = || parts(node).into_iter().all(is_pure_node);
    match node.kind() {
        "Literal" | "TemplateLiteral" => is_modeled(node),
        "Identifier" | "ThisExpression" => true,
        "UnaryExpression" | "BinaryExpression" => {
            is_modeled(node) && node.text("operator").as_deref().is_some_and(is_pure_operator) && all()
        }
        "LogicalExpression" | "ConditionalExpression" => all(),
        "MemberExpression" => {
            is_modeled(node) && (node.flag("computed") || node.node("object").is_some()) && all()
        }
        "CallExpression" => is_modeled(node) && is_pure_callee(node.node("callee")) && all(),
        _ => false,
    }
}

pub fn to_term(node: Node, source: &str) -> Term {
    to_typed_term(node, source, &|_| false)
}

/// `toTerm` with `isBoolean`: a node the test accepts is marked as holding a boolean.
pub fn to_typed_term(node: Node, source: &str, is_boolean: &dyn Fn(Node) -> bool) -> Term {
    let children: Vec<Term> = parts(node)
        .into_iter()
        .map(|part| to_typed_term(part, source, is_boolean))
        .collect();
    if is_transparent(node) {
        return children
            .into_iter()
            .next()
            .unwrap_or_else(|| opaque(node, text_of(source, node)));
    }
    let shape = if is_composite(node) {
        composite(node, children)
    } else {
        leaf(node, source)
    };
    let mut placed = shape.placed(Some((node.start(), node.end())));
    placed.boolean = is_boolean(node);
    placed
}
