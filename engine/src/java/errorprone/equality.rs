//! Reference equality of boxed primitives, and the fixes AbstractReferenceEquality offers.
use super::consts::{constant, Const};
use super::fixes::Fix;
use super::operators::operator;
use super::parts::arguments;
use super::qualify::qualify;
use super::Context;
use super::flow_nullness::{self, Answer, Nullness};
use super::symbol_key::same_symbol as same_variable;
use crate::engine::source::parent;
use crate::java::javac::locals::Found;
use crate::java::types::expr::{unwrap, Binding, Receiver};
use crate::java::types::model::Type;
use tree_sitter::Node;

const BOXED: &str = "Comparison using reference equality instead of value equality. Reference equality of boxed primitive types is usually not useful, as they are value objects, and it is bug-prone, as instances are cached for some values but not others.";

fn boxed(context: &Context, operand: Node) -> bool {
    match context.resolver.type_of(operand) {
        Some(kind @ Type::Class(..)) => matches!(kind.unboxed_or_same(), Type::Primitive(_)),
        _ => false,
    }
}

/// Whether the node sits in a `case` guard: the resolver has no type for a pattern variable read there, so a check that
/// needs one hands the file back instead of staying silent.
pub fn in_guard(node: Node) -> bool {
    std::iter::successors(Some(node), |node| parent(*node)).any(|node| node.kind() == "guard")
}

fn pair_matches<'t>(context: &Context<'t>, first: Node<'t>, second: Node<'t>, lhs: Node<'t>, rhs: Node<'t>) -> bool {
    (same_variable(context, first, lhs) && same_variable(context, second, rhs)) || (same_variable(context, first, rhs) && same_variable(context, second, lhs))
}

fn or_statement_fix(context: &Context, tree: Node, lhs: Node, rhs: Node) -> Option<Fix> {
    if context.text(operator(tree)?) != "==" {
        return None;
    }
    let above = parent(tree).filter(|above| above.kind() == "binary_expression" && operator(*above).is_some_and(|op| context.text(op) == "||"))?;
    if above.child_by_field_name("left")?.id() != tree.id() {
        return None;
    }
    let other = unwrap(above.child_by_field_name("right")?);
    if other.kind() != "method_invocation" {
        return None;
    }
    let args = arguments(other);
    let name = super::parts::name_text(context, other);
    let replacement = || Fix::replace(above.start_byte(), above.end_byte(), context.text(other));
    let is_static = |signature: &str| context.resolver.matches_sig(other, signature) && context.resolver.resolve_call(other).is_some_and(|call| call.method.is_static);
    let returns_boolean = context.resolver.resolve_call(other).is_some_and(|call| call.method.returns == Type::Primitive("boolean"));
    if returns_boolean && args.len() == 2 && ((name == "equals" && is_static("java.util.Objects#equals(java.lang.Object,java.lang.Object)")) || (name == "equal" && is_static("com.google.common.base.Objects#equal(java.lang.Object,java.lang.Object)"))) && pair_matches(context, args[0], args[1], lhs, rhs) {
        return Some(replacement());
    }
    if returns_boolean && args.len() == 1 && name == "equals" && context.resolver.matches_sig(other, "_#equals(java.lang.Object)") {
        let receiver = other.child_by_field_name("object")?;
        if pair_matches(context, receiver, args[0], lhs, rhs) {
            return Some(replacement());
        }
    }
    None
}

/// The fixes of `AbstractReferenceEquality.addFixes`: `Objects.equals` when the left side (after a constant moves to the
/// front) may be null, `equals` when it may be non-null. `None` when the nullness analysis is not sure of it.
pub fn equality_fixes(context: &Context, tree: Node) -> Option<Vec<Fix>> {
    let (Some(mut lhs), Some(mut rhs), Some(op)) = (tree.child_by_field_name("left"), tree.child_by_field_name("right"), operator(tree)) else { return Some(Vec::new()) };
    if let Some(fix) = or_statement_fix(context, tree, lhs, rhs) {
        return Some(vec![fix]);
    }
    if constant(context, lhs).is_none() && constant(context, rhs).is_some() {
        std::mem::swap(&mut lhs, &mut rhs);
    }
    let prefix = if context.text(op) == "!=" { "!" } else { "" };
    let (left, right) = (context.text(lhs), context.text(rhs));
    let (start, end) = (tree.start_byte(), tree.end_byte());
    let Answer::Known(nullness) = flow_nullness::nullness(context, lhs) else { return None };
    let mut fixes = Vec::new();
    if nullness != Nullness::NonNull {
        let objects = qualify(context, tree, "java.util.Objects");
        fixes.push(Fix::replace(start, end, format!("{prefix}{objects}.equals({left}, {right})")).with_imports());
    }
    if nullness != Nullness::Null {
        let shown = if lhs.kind() == "binary_expression" { format!("({left})") } else { left.to_string() };
        fixes.push(Fix::replace(start, end, format!("{prefix}{shown}.equals({right})")));
    }
    Some(fixes)
}

/// Whether a call compares the same two operands by value: `a.equals(b)`, `a.compareTo(b)`, `Objects.equals(a, b)`,
/// in either order.
fn compares_pair<'t>(context: &Context<'t>, call: Node<'t>, lhs: Node<'t>, rhs: Node<'t>) -> bool {
    let name = super::parts::name_text(context, call);
    let args = arguments(call);
    match (call.child_by_field_name("object"), args.as_slice()) {
        (Some(receiver), [only]) if matches!(name, "equals" | "compareTo") => pair_matches(context, unwrap(receiver), unwrap(*only), lhs, rhs),
        (_, [first, second]) if matches!(name, "equals" | "equal" | "compare") => pair_matches(context, unwrap(*first), unwrap(*second), lhs, rhs),
        _ => false,
    }
}

/// The operand of `x == null` or `null == x`.
fn null_tested(node: Node) -> Option<Node> {
    let node = unwrap(node);
    let (left, right) = (unwrap(node.child_by_field_name("left")?), unwrap(node.child_by_field_name("right")?));
    match (left.kind(), right.kind()) {
        (_, "null_literal") => Some(left),
        ("null_literal", _) => Some(right),
        _ => None,
    }
}

/// Whether an operand names a local variable or parameter: a field or a call may hold another value by the time the
/// comparison runs.
fn local<'t>(context: &Context<'t>, operand: Node<'t>) -> bool {
    operand.kind() == "identifier" && matches!(crate::java::javac::locals::declaration(context.resolver, context.scopes(), operand, context.text(operand)), Some(Found::Local(_)))
}

/// Whether a condition is `a == null || b == null` for the pair.
fn either_null<'t>(context: &Context<'t>, condition: Node<'t>, lhs: Node<'t>, rhs: Node<'t>) -> bool {
    let condition = unwrap(condition);
    if condition.kind() != "binary_expression" || operator(condition).is_none_or(|op| context.text(op) != "||") {
        return false;
    }
    let tested = |side: &str| condition.child_by_field_name(side).and_then(null_tested);
    matches!((tested("left"), tested("right")), (Some(first), Some(second)) if pair_matches(context, first, second, lhs, rhs))
}

/// Whether `==` or `!=` on two objects is meant as identity: the expression around it also compares the same pair by
/// value (`a == b || a.compareTo(b) == 0`, the fast path before `equals`), or it sits in the branch an `if` or `?:`
/// takes when one of the pair is null (`if (a == null || b == null) return a != b;`), where it only tells which one.
/// ReferenceEquality and BoxedPrimitiveEquality both skip these.
pub fn deliberate_identity<'t>(context: &Context<'t>, node: Node<'t>) -> bool {
    let (Some(lhs), Some(rhs)) = (node.child_by_field_name("left").map(unwrap), node.child_by_field_name("right").map(unwrap)) else { return false };
    let mut top = node;
    while let Some(above) = parent(top).filter(|above| matches!(above.kind(), "binary_expression" | "parenthesized_expression" | "unary_expression")) {
        top = above;
    }
    let mut backed = false;
    crate::engine::source::walk(top, |part| backed |= part.kind() == "method_invocation" && compares_pair(context, part, lhs, rhs));
    let mut inner = node;
    while let Some(above) = parent(inner).filter(|above| !matches!(above.kind(), "method_declaration" | "lambda_expression" | "class_body")) {
        let branch = matches!(above.kind(), "if_statement" | "ternary_expression") && above.child_by_field_name("consequence").is_some_and(|taken| taken.id() == inner.id());
        let fixed = |side: Node<'t>| local(context, side) && !reassigned(context, inner, side);
        backed |= branch && fixed(lhs) && fixed(rhs) && above.child_by_field_name("condition").is_some_and(|condition| either_null(context, condition, lhs, rhs));
        inner = above;
    }
    backed
}

const ELEMENT_STEPS: [&str; 8] = ["filter", "anyMatch", "allMatch", "noneMatch", "forEach", "peek", "takeWhile", "dropWhile"];
const CACHED_BOXES: [&str; 5] = ["java.lang.Integer", "java.lang.Long", "java.lang.Short", "java.lang.Byte", "java.lang.Character"];

/// `Boolean.TRUE` or `Boolean.FALSE`: autoboxing, `Boolean.valueOf` and the usual binders hand back these two
/// instances, so `==` against one of them is a null-safe value test. Only `new Boolean(...)` makes another instance,
/// and that side is checked by the caller.
fn boolean_constant(context: &Context, operand: Node) -> bool {
    let operand = unwrap(operand);
    let named = |written: Node| matches!(context.text(written), "TRUE" | "FALSE");
    match operand.kind() {
        "field_access" => {
            let owner = operand.child_by_field_name("object").and_then(|object| context.resolver.receiver(object));
            operand.child_by_field_name("field").is_some_and(named) && matches!(owner, Some(Receiver::Static(owner)) if owner == "java.lang.Boolean")
        }
        "identifier" => named(operand) && matches!(context.resolver.binding(operand, context.text(operand)), Some(Binding::Field(_, info, _)) if info.name == "java.lang.Boolean"),
        _ => false,
    }
}

/// Whether a constant fits the box cache of `Integer.valueOf` and its siblings (-128 to 127).
fn small(value: Option<Const>) -> bool {
    match value {
        Some(Const::Int(value)) => (-128..=127).contains(&value),
        Some(Const::Long(value)) => (-128..=127).contains(&value),
        Some(Const::Char(value)) => value <= 127,
        _ => false,
    }
}

/// Whether anything in `scope` assigns or increments the variable `usage` reads.
pub fn reassigned<'t>(context: &Context<'t>, scope: Node<'t>, usage: Node<'t>) -> bool {
    let mut written = false;
    crate::engine::source::walk(scope, |part| {
        let target = match part.kind() {
            "assignment_expression" => part.child_by_field_name("left"),
            "update_expression" => part.named_child(0),
            _ => None,
        };
        written |= target.is_some_and(|target| target.kind() == "identifier" && same_variable(context, target, usage));
    });
    written
}

/// Whether a boxed operand can only hold a value of the box cache: a small constant, `Integer.valueOf(3)`, a local
/// that is never reassigned and starts as one, or the parameter of a lambda handed to a call on `Stream.of(...)`,
/// `List.of(...)` or `Arrays.asList(...)` of such values. `==` on two of them is value equality.
fn cached_box(context: &Context, operand: Node, depth: usize) -> bool {
    let operand = unwrap(operand);
    if depth > 8 {
        return false;
    }
    if small(constant(context, operand)) {
        return true;
    }
    match operand.kind() {
        "method_invocation" => {
            let declared = context.resolver.resolve_call(operand).is_some_and(|call| call.method.is_static && CACHED_BOXES.contains(&call.declaring.as_str()));
            let args = arguments(operand);
            super::parts::name_text(context, operand) == "valueOf" && declared && args.len() == 1 && small(constant(context, args[0]))
        }
        "identifier" => match crate::java::javac::locals::declaration(context.resolver, context.scopes(), operand, context.text(operand)) {
            Some(Found::Local(declared)) => cached_local(context, declared, operand, depth),
            _ => false,
        },
        _ => false,
    }
}

fn cached_local(context: &Context, declared: Node, usage: Node, depth: usize) -> bool {
    if declared.kind() == "variable_declarator" {
        let scope = parent(declared).and_then(parent);
        return scope.is_some_and(|scope| !reassigned(context, scope, usage)) && declared.child_by_field_name("value").is_some_and(|value| cached_box(context, value, depth + 1));
    }
    let Some((lambda, step)) = element_step(context, declared) else { return false };
    let source = step.child_by_field_name("object").map(unwrap);
    let listed = source.filter(|source| source.kind() == "method_invocation" && matches!(super::parts::name_text(context, *source), "of" | "asList"));
    let values = listed.is_some_and(|source| {
        let owner = context.resolver.resolve_call(source).map(|call| call.declaring);
        let args = arguments(source);
        matches!(owner.as_deref(), Some("java.util.stream.Stream" | "java.util.List" | "java.util.Set" | "java.util.Arrays")) && !args.is_empty() && args.iter().all(|arg| cached_box(context, *arg, depth + 1))
    });
    values && lambda.child_by_field_name("body").is_some_and(|body| !reassigned(context, body, usage))
}

/// The lambda and the call it is the one argument of, when `declared` is that lambda's parameter and the call is a step
/// that hands it each element as it is: `reduce` and `collect` hand it other values too.
pub fn element_step<'t>(context: &Context<'t>, declared: Node<'t>) -> Option<(Node<'t>, Node<'t>)> {
    let lambda = crate::engine::source::ancestor(declared, &["lambda_expression"])?;
    let parameter = lambda.child_by_field_name("parameters").is_some_and(|list| list.start_byte() <= declared.start_byte() && declared.end_byte() <= list.end_byte());
    let step = parent(lambda).filter(|list| parameter && list.named_child_count() == 1).and_then(parent).filter(|call| call.kind() == "method_invocation");
    step.filter(|call| ELEMENT_STEPS.contains(&super::parts::name_text(context, *call))).map(|call| (lambda, call))
}

pub fn boxed_primitive_equality(context: &Context, node: Node) {
    if node.kind() != "binary_expression" {
        return;
    }
    let Some(op) = operator(node).filter(|op| matches!(context.text(*op), "==" | "!=")) else { return };
    let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else { return };
    if left.kind() == "null_literal" || right.kind() == "null_literal" {
        return;
    }
    let unknown = |side: Node| context.resolver.type_of(side).is_none();
    if in_guard(node) && (unknown(left) || unknown(right)) {
        return context.hand_back("BoxedPrimitiveEquality", node);
    }
    if !boxed(context, left) || !boxed(context, right) {
        return;
    }
    let cached = cached_box(context, left, 0) && cached_box(context, right, 0);
    let created = |side: Node| unwrap(side).kind() == "object_creation_expression";
    let canonical = (boolean_constant(context, left) && !created(right)) || (boolean_constant(context, right) && !created(left));
    if canonical || cached || deliberate_identity(context, node) {
        return;
    }
    let Some(fixes) = equality_fixes(context, node) else { return context.hand_back("BoxedPrimitiveEquality", node) };
    context.report_fixed("BoxedPrimitiveEquality", node, op.start_byte(), BOXED, &fixes);
}

const OPTIONAL_CLASSES: [&str; 2] = ["com.google.common.base.Optional", "java.util.Optional"];

/// OptionalEquality: `==` or `!=` where neither operand is the `null` literal and both have an `Optional` type, Guava's
/// or the JDK's, by erasure.
pub fn optional_equality(context: &Context, node: Node) {
    if node.kind() != "binary_expression" {
        return;
    }
    let Some(op) = operator(node).filter(|op| matches!(context.text(*op), "==" | "!=")) else { return };
    for side in ["left", "right"] {
        let Some(operand) = node.child_by_field_name(side) else { return };
        let optional = matches!(context.resolver.type_of(operand), Some(Type::Class(name, _)) if OPTIONAL_CLASSES.contains(&name.as_str()));
        if operand.kind() == "null_literal" || !optional {
            return;
        }
    }
    let Some(fixes) = equality_fixes(context, node) else { return context.hand_back("OptionalEquality", node) };
    context.report_fixed("OptionalEquality", node, op.start_byte(), "Comparison using reference equality instead of value equality", &fixes);
}
