//! Checks on operators.
use super::Context;
use super::fixes::Fix;
use crate::engine::source::parent;
use crate::java::types::model::{OBJECT, Type, flag};
use tree_sitter::Node;

pub fn operator<'t>(binary: Node<'t>) -> Option<Node<'t>> {
    binary.child_by_field_name("operator")
}

fn precedence(operator: &str) -> u8 {
    match operator {
        "||" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" | "!=" => 6,
        "<" | ">" | "<=" | ">=" => 7,
        "<<" | ">>" | ">>>" => 8,
        "+" | "-" => 9,
        _ => 10,
    }
}

fn conditional(operator: &str) -> bool {
    matches!(operator, "&" | "|" | "^" | "&&" | "||")
}

fn shift(operator: &str) -> bool {
    matches!(operator, "<<" | ">>" | ">>>")
}

fn arithmetic(operator: &str) -> bool {
    matches!(operator, "+" | "*" | "/" | "-")
}

const PRECEDENCE: &str = "Use grouping parenthesis to make the operator precedence explicit";

pub fn operator_precedence(context: &Context, node: Node) {
    match node.kind() {
        "binary_expression" => {
            let Some(above) = parent(node).filter(|above| above.kind() == "binary_expression") else { return };
            let (Some(own), Some(outer)) = (operator(node), operator(above)) else { return };
            let (this, that) = (context.text(own), context.text(outer));
            let confusing = (conditional(this) && conditional(that))
                || (shift(this) && arithmetic(that))
                || (shift(that) && arithmetic(this));
            if precedence(this) != precedence(that) && confusing {
                context.report_fixed("OperatorPrecedence", node, own.start_byte(), PRECEDENCE, &[precedence_fix(context, node, this)]);
            }
        }
        "ternary_expression" => {
            let Some(condition) = node.child_by_field_name("condition").filter(|c| c.kind() == "binary_expression") else { return };
            let Some(own) = operator(condition) else { return };
            if !conditional(context.text(own)) {
                return;
            }
            let boolean = match context.resolver.type_of(node) {
                Some(Type::Primitive(name)) => name == "boolean",
                Some(Type::Class(name, _)) => name == "java.lang.Boolean",
                _ => false,
            };
            if boolean {
                let fix = Fix::new().insert(condition.start_byte(), "(").insert(condition.end_byte(), ")");
                context.report_fixed("OperatorPrecedence", condition, own.start_byte(), PRECEDENCE, &[fix]);
            }
        }
        _ => {}
    }
}

/// `(a && b) && c` becomes `(a && b && c)`, anything else gets parentheses around it.
fn precedence_fix(context: &Context, node: Node, kind: &str) -> Fix {
    let (start, end) = (node.start_byte(), node.end_byte());
    let basic = Fix::new().insert(start, "(").insert(end, ")");
    let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else { return basic };
    let parenthesized = |side: Node| side.kind() == "parenthesized_expression";
    if !matches!(kind, "&&" | "||" | "+") || parenthesized(left) == parenthesized(right) {
        return basic;
    }
    let inner = stripped(if parenthesized(left) { left } else { right });
    if inner.kind() != "binary_expression" || operator(inner).is_none_or(|own| context.text(own) != kind) {
        return basic;
    }
    if parenthesized(right) {
        Fix::new().insert(start, "(").delete(right.start_byte(), right.start_byte() + 1).insert(end, "")
    } else {
        Fix::new().insert(start, "").delete(left.end_byte() - 1, left.end_byte()).insert(end, ")")
    }
}

fn stripped(mut node: Node) -> Node {
    while node.kind() == "parenthesized_expression" {
        let Some(inner) = node.named_child(0) else { break };
        node = inner;
    }
    node
}

fn declares_equals(context: &Context, class: &str) -> bool {
    let index = context.resolver.index;
    std::iter::once(class.to_string()).chain(super::hierarchy::closure(index, class)).filter(|name| name != OBJECT).any(|name| {
        index.get(&name).is_some_and(|info| {
            info.methods.iter().any(|method| {
                method.name == "equals" && !method.is_static && method.parameters.len() == 1 && method.parameters[0].name() == OBJECT
            })
        })
    })
}

/// A class outside the JDK, or any type of the run's sources, that declares no `equals` and has no known subtype
/// declaring one: `Objects.equals` would compare identities too, so `==` says what the code means. A JDK type stays
/// reported, since a JDK subtype the index has not read may compare by value (`Number`, `CharSequence`).
fn identity_only(context: &Context, class: &str) -> bool {
    let index = context.resolver.index;
    let jdk = ["java.", "javax.", "jdk.", "sun."].iter().any(|prefix| class.starts_with(prefix));
    (index.from_source(class) || !jdk) && !index.overridden_in_sources(class, "equals", 1)
}

fn reference_equality_is_value_equality(context: &Context, class: &str, depth: usize) -> bool {
    let index = context.resolver.index;
    if depth > 1000 {
        return false;
    }
    if class.contains('&') {
        return false;
    }
    if index.is_subtype(class, "java.lang.Enum") {
        return true;
    }
    if declares_equals(context, class) {
        return false;
    }
    let Some(info) = index.get(class) else { return false };
    if info.flags & flag::FINAL != 0 || identity_only(context, class) {
        return true;
    }
    info.permitted.as_ref().is_some_and(|permitted| permitted.iter().all(|sub| reference_equality_is_value_equality(context, sub, depth + 1)))
}

fn overrides_named(context: &Context, class: &str, method: Node, base: &str, name: &str) -> bool {
    let Some((origin, own)) = super::hierarchy::declared_method(context, method) else { return false };
    if own.name != name || origin.name != class || !context.resolver.index.is_subtype(class, base) {
        return false;
    }
    let index = context.resolver.index;
    index.get(base).is_some_and(|declaring| {
        declaring.methods.iter().any(|other| other.name == name && super::hierarchy::sub_signature(index, origin, own, declaring, other))
    })
}

fn in_comparison_method(context: &Context, at: Node, class: &str, kind: &Type) -> bool {
    if let Some(lambda) = crate::engine::source::ancestor(at, &["lambda_expression"]) {
        return matches!(context.resolver.type_of(lambda), Some(Type::Class(name, _)) if name == "java.util.Comparator");
    }
    let Some(method) = crate::engine::source::ancestor(at, &["method_declaration", "class_body", "interface_body", "enum_body"])
        .filter(|found| found.kind() == "method_declaration")
    else {
        return false;
    };
    if crate::java::helpers::has_modifier(method, "static") {
        return false;
    }
    if overrides_named(context, class, method, "java.util.Comparator", "compare") {
        return true;
    }
    (overrides_named(context, class, method, "java.lang.Comparable", "compareTo") || overrides_named(context, class, method, OBJECT, "equals"))
        && kind.erased().name() == class
}

/// `p != this` where `p` is each element of a scan, the parameter of a lambda handed to `filter`, `anyMatch` and the
/// like or an enhanced `for` variable the loop does not reassign, leaves the object itself out of its siblings: identity
/// is the point. `this == other` on a parameter, a field or a call stays reported, as Error Prone does.
fn excludes_self(context: &Context, node: Node) -> bool {
    let operand = |side: &str| node.child_by_field_name(side).map(stripped);
    let (Some(left), Some(right)) = (operand("left"), operand("right")) else { return false };
    let element = match (left.kind(), right.kind()) {
        ("this", _) => right,
        (_, "this") => left,
        _ => return false,
    };
    let declared = match crate::java::javac::locals::declaration(context.resolver, context.scopes(), element, context.text(element)) {
        Some(crate::java::javac::locals::Found::Local(declared)) if element.kind() == "identifier" => declared,
        _ => return false,
    };
    let body = match declared.kind() {
        "enhanced_for_statement" => declared.child_by_field_name("body"),
        _ => super::equality::element_step(context, declared).and_then(|(lambda, _)| lambda.child_by_field_name("body")),
    };
    body.is_some_and(|body| !super::equality::reassigned(context, body, element))
}

pub fn reference_equality(context: &Context, node: Node) {
    if node.kind() != "binary_expression" {
        return;
    }
    let Some(own) = operator(node).filter(|own| matches!(context.text(*own), "==" | "!=")) else { return };
    let Some(class) = crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, node) else { return };
    for side in ["left", "right"] {
        let Some(operand) = node.child_by_field_name(side) else { return };
        if operand.kind() == "null_literal" {
            return;
        }
        let Some(kind) = context.resolver.type_of(operand) else {
            if super::equality::in_guard(node) {
                context.hand_back("ReferenceEquality", node);
            }
            return;
        };
        if matches!(kind, Type::Primitive(_) | Type::Null) {
            return;
        }
        if in_comparison_method(context, node, &class, &kind) {
            return;
        }
        if let Type::Class(name, _) = &kind {
            if reference_equality_is_value_equality(context, name, 0) {
                return;
            }
        }
    }
    if excludes_self(context, node) || super::equality::value_safe_boxes(context, node) || super::identity::deliberate_identity(context, node) {
        return;
    }
    let Some(fixes) = super::equality::equality_fixes(context, node) else {
        context.hand_back("ReferenceEquality", node);
        return;
    };
    context.report_fixed("ReferenceEquality", node, own.start_byte(), "Comparison using reference equality instead of value equality", &fixes);
}

/// ReferenceEquality reads `==` and `!=` as written: a unicode escape that changes how javac reads the file, or a syntax
/// error, sends the file to Error Prone.
pub fn reference_equality_file(context: &Context, root: Node) {
    let text = &context.file.text;
    if super::null_argument::has_lexical_escape(context.file) || (root.has_error() && (text.contains("==") || text.contains("!="))) {
        context.hand_back("ReferenceEquality", root);
    }
}

const MEMORY_SEGMENT: &str = "java.lang.foreign.MemorySegment";

/// MemorySegmentReferenceEquality: `==` or `!=` where neither operand is the `null` literal and both are subtypes of
/// `MemorySegment` (a parenthesized `null` has the null type, a subtype of everything, as in javac). The check stays
/// quiet when the JDK on the class path does not have the class.
pub fn memory_segment_reference_equality(context: &Context, node: Node) {
    if node.kind() != "binary_expression" {
        return;
    }
    let Some(own) = operator(node).filter(|own| matches!(context.text(*own), "==" | "!=")) else { return };
    let index = context.resolver.index;
    if index.get(MEMORY_SEGMENT).is_none() {
        return;
    }
    for side in ["left", "right"] {
        let Some(operand) = node.child_by_field_name(side) else { return };
        let segment = operand.kind() != "null_literal"
            && match context.resolver.type_of(operand) {
                Some(Type::Null) => true,
                Some(Type::Class(name, _)) => index.is_subtype(&name, MEMORY_SEGMENT),
                _ => false,
            };
        if !segment {
            return;
        }
    }
    let Some(fixes) = super::equality::equality_fixes(context, node) else { return context.hand_back("MemorySegmentReferenceEquality", node) };
    context.report_fixed("MemorySegmentReferenceEquality", node, own.start_byte(), "Do not compare MemorySegments using reference equality.", &fixes);
}
