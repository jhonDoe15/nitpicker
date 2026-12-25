//! Our filter on the upstream reports: numbers that name a module-level constant, HTTP status codes in the places a
//! status goes, and the digits of `toFixed` and `toPrecision`.
use super::numbers::Number;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];
const STATUS_PROPERTIES: [&str; 2] = ["status", "statusCode"];
const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];
const DIGITS_METHODS: [&str; 2] = ["toFixed", "toPrecision"];
const FIRST: &[usize] = &[0];
const SECOND: &[usize] = &[1];
const EITHER: &[usize] = &[0, 1];

fn is_module_level_constant(declarator: Node) -> bool {
    let Some(declaration) = declarator.parent() else {
        return false;
    };
    let Some(owner) = declaration.parent() else {
        return false;
    };
    declaration.text("kind").as_deref() == Some("const")
        && (owner.is("Program")
            || (owner.is("ExportNamedDeclaration") && owner.parent().is_some_and(|program| program.is("Program"))))
}

fn inside_module_constant(node: Node) -> bool {
    let mut current = node;
    loop {
        if FUNCTIONS.contains(&current.kind()) {
            return false;
        }
        let Some(parent) = current.parent() else { return false };
        if parent.is("VariableDeclarator") && parent.node("init") == Some(current) {
            return is_module_level_constant(parent);
        }
        current = parent;
    }
}

fn member_name(callee: Node) -> Option<String> {
    callee
        .is("MemberExpression")
        .then(|| {
            callee
                .node("property")
                .and_then(|property| property.name())
                .map(Cow::into_owned)
        })
        .flatten()
}

fn callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        callee.name().map(Cow::into_owned)
    } else {
        member_name(callee)
    }
}

fn status_positions(callee: Node) -> &'static [usize] {
    let Some(name) = callee_name(callee) else { return &[] };
    let named = match name.as_str() {
        "status" | "sendStatus" | "code" | "writeHead" => Some(FIRST),
        "text" | "json" | "body" | "html" => Some(SECOND),
        "redirect" | "throw" => Some(EITHER),
        _ => None,
    };
    let function = (callee.is("Identifier") && matches!(name.as_str(), "error" | "fail")).then_some(FIRST);
    named
        .or(function)
        .unwrap_or(if name.ends_with("Error") || name.ends_with("Exception") {
            EITHER
        } else {
            &[]
        })
}

fn is_status_property(expression: Node) -> bool {
    let member = if expression.is("ChainExpression") {
        expression.node("expression")
    } else {
        Some(expression)
    };
    member.is_some_and(|member| {
        member.is("MemberExpression")
            && !member.flag("computed")
            && member
                .node("property")
                .and_then(|property| property.name())
                .is_some_and(|name| STATUS_PROPERTIES.contains(&name.as_ref()))
    })
}

fn is_status_call_argument(node: Node, parent: Node) -> bool {
    if !parent.is("CallExpression") && !parent.is("NewExpression") {
        return false;
    }
    let Some(index) = parent
        .list("arguments")
        .iter()
        .position(|argument| *argument == Some(node))
    else {
        return false;
    };
    parent
        .node("callee")
        .is_some_and(|callee| status_positions(callee).contains(&index))
}

fn is_status_comparison(node: Node, parent: Node) -> bool {
    if parent.is("BinaryExpression")
        && parent
            .text("operator")
            .is_some_and(|operator| EQUALITY.contains(&operator.as_ref()))
    {
        let other = if parent.node("left") == Some(node) {
            parent.node("right")
        } else {
            parent.node("left")
        };
        return other.is_some_and(is_status_property);
    }
    parent.is("AssignmentExpression")
        && parent.node("right") == Some(node)
        && parent.node("left").is_some_and(is_status_property)
}

fn is_status_code(node: Node) -> bool {
    let Some(Number::Float(value)) = Number::of_literal(node).filter(|_| !node.has("bigint")) else {
        return false;
    };
    let Some(parent) = node.parent() else { return false };
    value.fract() == 0.0
        && (100.0..=599.0).contains(&value)
        && (is_status_call_argument(node, parent) || is_status_comparison(node, parent))
}

fn is_digits_argument(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.is("CallExpression")
            && parent
                .node("callee")
                .and_then(member_name)
                .is_some_and(|name| DIGITS_METHODS.contains(&name.as_str()))
    })
}

pub fn is_allowed(node: Node) -> bool {
    inside_module_constant(node) || is_status_code(node) || is_digits_argument(node)
}
