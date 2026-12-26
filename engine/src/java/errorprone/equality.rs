//! Reference equality of boxed primitives, and the fixes AbstractReferenceEquality offers.
use super::Context;
use super::consts::{Const, constant};
use super::fixes::Fix;
use super::flow_nullness::{self, Answer, Nullness};
use super::operators::operator;
use super::parts::arguments;
use super::qualify::qualify;
use super::symbol_key::same_symbol as same_variable;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::parent;
use crate::java::javac::locals::Found;
use crate::java::types::expr::{Binding, Receiver, unwrap};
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

pub fn pair_matches<'t>(
    context: &Context<'t>,
    first: Node<'t>,
    second: Node<'t>,
    lhs: Node<'t>,
    rhs: Node<'t>,
) -> bool {
    (same_variable(context, first, lhs) && same_variable(context, second, rhs))
        || (same_variable(context, first, rhs) && same_variable(context, second, lhs))
}

fn or_statement_fix(context: &Context, tree: Node, lhs: Node, rhs: Node) -> Option<Fix> {
    if context.text(operator(tree)?) != "==" {
        return None;
    }
    let above = parent(tree).filter(|above| {
        above.kind() == "binary_expression" && operator(*above).is_some_and(|op| context.text(op) == "||")
    })?;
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
    let is_static = |signature: &str| {
        context.resolver.matches_sig(other, signature)
            && context
                .resolver
                .resolve_call(other)
                .is_some_and(|call| call.method.is_static)
    };
    let returns_boolean = context
        .resolver
        .resolve_call(other)
        .is_some_and(|call| call.method.returns == Type::Primitive("boolean"));
    if returns_boolean
        && args.len() == 2
        && ((name == "equals" && is_static("java.util.Objects#equals(java.lang.Object,java.lang.Object)"))
            || (name == "equal"
                && is_static("com.google.common.base.Objects#equal(java.lang.Object,java.lang.Object)")))
        && pair_matches(context, args[0], args[1], lhs, rhs)
    {
        return Some(replacement());
    }
    if returns_boolean
        && args.len() == 1
        && name == "equals"
        && context.resolver.matches_sig(other, "_#equals(java.lang.Object)")
    {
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
    let (Some(mut lhs), Some(mut rhs), Some(op)) = (
        tree.child_by_field_name("left"),
        tree.child_by_field_name("right"),
        operator(tree),
    ) else {
        return Some(Vec::new());
    };
    if let Some(fix) = or_statement_fix(context, tree, lhs, rhs) {
        return Some(vec![fix]);
    }
    if constant(context, lhs).is_none() && constant(context, rhs).is_some() {
        std::mem::swap(&mut lhs, &mut rhs);
    }
    let prefix = if context.text(op) == "!=" { "!" } else { "" };
    let (left, right) = (context.text(lhs), context.text(rhs));
    let (start, end) = (tree.start_byte(), tree.end_byte());
    let Answer::Known(nullness) = flow_nullness::nullness(context, lhs) else {
        return None;
    };
    let mut fixes = Vec::new();
    if nullness != Nullness::NonNull {
        let objects = qualify(context, tree, "java.util.Objects");
        fixes.push(Fix::replace(start, end, format!("{prefix}{objects}.equals({left}, {right})")).with_imports());
    }
    if nullness != Nullness::Null {
        let shown = if lhs.kind() == "binary_expression" {
            format!("({left})")
        } else {
            left.to_string()
        };
        fixes.push(Fix::replace(start, end, format!("{prefix}{shown}.equals({right})")));
    }
    Some(fixes)
}

const ELEMENT_STEPS: [&str; 8] = [
    "filter",
    "anyMatch",
    "allMatch",
    "noneMatch",
    "forEach",
    "peek",
    "takeWhile",
    "dropWhile",
];
const CACHED_BOXES: [&str; 5] = [
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Byte",
    "java.lang.Character",
];

/// `Boolean.TRUE` or `Boolean.FALSE`, written as such. `==` against one of them tests the value only when the other
/// side is one of these two instances too (see `canonical_boolean`): `new Boolean(...)` and deserialization make
/// others.
fn boolean_constant(context: &Context, operand: Node) -> bool {
    let operand = unwrap(operand);
    let named = |written: Node| matches!(context.text(written), "TRUE" | "FALSE");
    match operand.kind() {
        "field_access" => {
            let owner = operand
                .child_by_field_name("object")
                .and_then(|object| context.resolver.receiver(object));
            operand.child_by_field_name("field").is_some_and(named)
                && matches!(owner, Some(Receiver::Static(owner)) if owner == "java.lang.Boolean")
        }
        "identifier" => {
            named(operand)
                && matches!(
                    context.resolver.binding(operand, context.text(operand)),
                    Some(Binding::Field(_, info, _)) if info.name == "java.lang.Boolean"
                )
        }
        _ => false,
    }
}

/// Whether a `Boolean` can only be `Boolean.TRUE` or `Boolean.FALSE`: one of them written out, `Boolean.valueOf(...)`,
/// a `boolean` being autoboxed, or a local never reassigned that starts as one of those. A parameter, a field, a call
/// returning `Boolean` or a cast may hold any instance.
fn canonical_boolean(context: &Context, operand: Node, depth: usize) -> bool {
    let operand = unwrap(operand);
    if depth > 8 {
        return false;
    }
    if boolean_constant(context, operand)
        || matches!(context.resolver.type_of(operand), Some(Type::Primitive("boolean")))
    {
        return true;
    }
    match operand.kind() {
        "method_invocation" => {
            let declared = context
                .resolver
                .resolve_call(operand)
                .is_some_and(|call| call.method.is_static && call.declaring == "java.lang.Boolean");
            declared && super::parts::name_text(context, operand) == "valueOf"
        }
        "identifier" => match crate::java::javac::locals::declaration(
            context.resolver,
            context.scopes(),
            operand,
            context.text(operand),
        ) {
            Some(Found::Local(declared)) => fixed_value(context, declared, operand)
                .is_some_and(|value| canonical_boolean(context, value, depth + 1)),
            _ => false,
        },
        _ => false,
    }
}

/// The initial value of a local declared with one that nothing in its scope reassigns. A local declared in a case
/// group of an old-style `switch` stays in scope in the later groups, so the whole switch block is its scope.
fn fixed_value<'t>(context: &Context<'t>, declared: Node<'t>, usage: Node<'t>) -> Option<Node<'t>> {
    let scope = parent(declared)
        .filter(|_| declared.kind() == "variable_declarator")
        .and_then(parent)?;
    if scope.kind() == "switch_block_statement_group" {
        // Later groups see the local too, and a name there may not resolve to it: any write to the name counts.
        let name = declared.child_by_field_name("name").map(|name| context.text(name))?;
        let mut written = false;
        crate::engine::source::walk(parent(scope)?, |part| {
            written |= written_variable(part).is_some_and(|target| context.text(target) == name);
        });
        return (!written).then(|| declared.child_by_field_name("value")).flatten();
    }
    (!reassigned(context, scope, usage))
        .then(|| declared.child_by_field_name("value"))
        .flatten()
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
        written |= written_variable(part).is_some_and(|target| same_variable(context, target, usage));
    });
    written
}

/// The variable an assignment or `++`/`--` writes when it names one, also through parentheses (`(x)++`, `(x) = v`).
fn written_variable(part: Node) -> Option<Node> {
    let target = match part.kind() {
        "assignment_expression" => part.child_by_field_name("left"),
        "update_expression" => part.named_child(0),
        _ => None,
    };
    target.map(unwrap).filter(|target| target.kind() == "identifier")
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
            let declared = context
                .resolver
                .resolve_call(operand)
                .is_some_and(|call| call.method.is_static && CACHED_BOXES.contains(&call.declaring.as_str()));
            let args = arguments(operand);
            super::parts::name_text(context, operand) == "valueOf"
                && declared
                && args.len() == 1
                && small(constant(context, args[0]))
        }
        "identifier" => match crate::java::javac::locals::declaration(
            context.resolver,
            context.scopes(),
            operand,
            context.text(operand),
        ) {
            Some(Found::Local(declared)) => cached_local(context, declared, operand, depth),
            _ => false,
        },
        _ => false,
    }
}

fn cached_local(context: &Context, declared: Node, usage: Node, depth: usize) -> bool {
    if declared.kind() == "variable_declarator" {
        return fixed_value(context, declared, usage).is_some_and(|value| cached_box(context, value, depth + 1));
    }
    let Some((lambda, step)) = element_step(context, declared) else {
        return false;
    };
    let source = step.child_by_field_name("object").map(unwrap);
    let listed = source.filter(|source| {
        source.kind() == "method_invocation" && matches!(super::parts::name_text(context, *source), "of" | "asList")
    });
    let values = listed.is_some_and(|source| {
        let owner = context.resolver.resolve_call(source).map(|call| call.declaring);
        let args = arguments(source);
        matches!(
            owner.as_deref(),
            Some("java.util.stream.Stream" | "java.util.List" | "java.util.Set" | "java.util.Arrays")
        ) && !args.is_empty()
            && args.iter().all(|arg| cached_box(context, *arg, depth + 1))
    });
    values
        && lambda
            .child_by_field_name("body")
            .is_some_and(|body| !reassigned(context, body, usage))
}

/// The lambda and the call it is the one argument of, when `declared` is that lambda's parameter and the call is a step
/// that hands it each element as it is: `reduce` and `collect` hand it other values too.
pub fn element_step<'t>(context: &Context<'t>, declared: Node<'t>) -> Option<(Node<'t>, Node<'t>)> {
    let lambda = crate::engine::source::ancestor(declared, &["lambda_expression"])?;
    let parameter = lambda
        .child_by_field_name("parameters")
        .is_some_and(|list| list.start_byte() <= declared.start_byte() && declared.end_byte() <= list.end_byte());
    let step = parent(lambda)
        .filter(|list| parameter && list.named_child_count() == 1)
        .and_then(parent)
        .filter(|call| call.kind() == "method_invocation");
    step.filter(|call| ELEMENT_STEPS.contains(&super::parts::name_text(context, *call)))
        .map(|call| (lambda, call))
}

/// Whether `==` on two boxes can only compare values: one side is `Boolean.TRUE` or `Boolean.FALSE` and the other can
/// only be one of those two instances, or both can only be cached boxes.
pub fn value_safe_boxes(context: &Context, node: Node) -> bool {
    let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
        return false;
    };
    if !boxed(context, left) || !boxed(context, right) {
        return false;
    }
    let canonical = (boolean_constant(context, left) && canonical_boolean(context, right, 0))
        || (boolean_constant(context, right) && canonical_boolean(context, left, 0));
    canonical || (cached_box(context, left, 0) && cached_box(context, right, 0))
}

/// The one decision BoxedPrimitiveEquality, ReferenceEquality and the hardened SpotBugs port share: `==` or `!=` that
/// can only compare values, or that is meant as identity (the fast path and the null branch of `identity.rs`).
pub fn equality_skipped(context: &Context, node: Node) -> bool {
    value_safe_boxes(context, node) || super::identity::deliberate_identity(context, node)
}

pub fn boxed_primitive_equality(context: &Context, node: Node) {
    if node.tag() != "binary_expression" {
        return;
    }
    let Some(op) = operator(node).filter(|op| matches!(context.text(*op), "==" | "!=")) else {
        return;
    };
    let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
        return;
    };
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
    if equality_skipped(context, node) {
        return;
    }
    let Some(fixes) = equality_fixes(context, node) else {
        return context.hand_back("BoxedPrimitiveEquality", node);
    };
    context.report_fixed("BoxedPrimitiveEquality", node, op.start_byte(), BOXED, &fixes);
}

const OPTIONAL_CLASSES: [&str; 2] = ["com.google.common.base.Optional", "java.util.Optional"];

/// OptionalEquality: `==` or `!=` where neither operand is the `null` literal and both have an `Optional` type, Guava's
/// or the JDK's, by erasure.
pub fn optional_equality(context: &Context, node: Node) {
    if node.tag() != "binary_expression" {
        return;
    }
    let Some(op) = operator(node).filter(|op| matches!(context.text(*op), "==" | "!=")) else {
        return;
    };
    for side in ["left", "right"] {
        let Some(operand) = node.child_by_field_name(side) else {
            return;
        };
        let optional = matches!(
            context.resolver.type_of(operand),
            Some(Type::Class(name, _)) if OPTIONAL_CLASSES.contains(&name.as_str())
        );
        if operand.kind() == "null_literal" || !optional {
            return;
        }
    }
    let Some(fixes) = equality_fixes(context, node) else {
        return context.hand_back("OptionalEquality", node);
    };
    context.report_fixed(
        "OptionalEquality",
        node,
        op.start_byte(),
        "Comparison using reference equality instead of value equality",
        &fixes,
    );
}
