//! What a comparison method returns, used as more than a sign, on the line in effect at the operation; priority 2:
//! - RV_NEGATING_RESULT_OF_COMPARETO: unary minus on the result of a method named `compareTo` or `compare`, whatever
//!   its class and parameters, directly or through a local that only holds such results. Negating the least `int`
//!   changes nothing. Hardened, not for a class of the JDK, whose results are never that number; its interfaces
//!   and the methods that take a comparator stay, because the project's own code may answer.
//! - RV_CHECK_COMPARETO_FOR_SPECIFIC_RETURN_VALUE: the result of `compareTo(Object)` or `compare(Object, Object)` of
//!   an interface, or of a class that is a `Comparable` or a `Comparator`, compared by `==` or `!=` with a constant
//!   other than 0, on either side. The parameters are the erased ones of the method called.
use super::super::Context;
use super::super::dumb::found::Found;
use super::super::dumb::numbers::source::called_place;
use super::super::dumb::numbers::values::{held, local, primitive, stores};
use super::super::equality::equals::is;
use super::super::idioms::called;
use super::super::idioms::encoding::written_owner;
use super::super::{hardened, names};
use super::{Method, operation, side, uncast, written};
use crate::java::types::expr::{Call, unwrap};
use crate::java::types::model::{OBJECT, Type, flag};
use tree_sitter::Node;

pub const NEGATED: &str = "RV_NEGATING_RESULT_OF_COMPARETO";
pub const SPECIFIC: &str = "RV_CHECK_COMPARETO_FOR_SPECIFIC_RETURN_VALUE";
const INTERFACES: &[&str] = &["java.lang.Comparable", "java.util.Comparator"];

struct Comparison {
    /// Whether code of the JDK answers, whose results are small numbers or differences of small ones. An interface may
    /// be the project's own, and so may a comparator that is handed over.
    jdk: bool,
    /// The method as SpotBugs names it in a message about code of this class.
    near: String,
    /// Whether the call says `compareTo(Object)` or `compare(Object, Object)` of a type that orders things.
    orders: bool,
    shown: String,
}

fn interface(context: &Context, class: &str) -> bool {
    let known = context.resolver.index.get(class);
    known.is_some_and(|info| info.is_interface)
}

/// Whether the method has code in a class, which SpotBugs then names instead of the type of the receiver.
fn concrete(context: &Context, call: &Call) -> bool {
    call.method.flags & flag::ABSTRACT == 0 && !interface(context, &call.declaring)
}

/// A method without its class when that is this one, and without the package when it is this one's.
fn near(context: &Context, own: &str, owner: &str, shown: &str) -> String {
    let inside = |start: &str| shown.strip_prefix(start)?.strip_prefix('.').map(str::to_string);
    let class = names::binary(context, own);
    let package = class.rsplit_once('.').map_or("", |(package, _)| package);
    if own == owner { inside(&class) } else { inside(package) }.unwrap_or_else(|| shown.to_string())
}

fn orders(context: &Context, class: &str) -> bool {
    let index = &context.resolver.index;
    interface(context, class) || INTERFACES.iter().any(|of| index.is_subtype(class, of))
}

fn direct(method: &Method, node: Node) -> Option<Comparison> {
    let context = method.context;
    if node.kind() != "method_invocation" || primitive(context, node) != Some("int") {
        return None;
    }
    let call = context.resolver.resolve_call(node)?;
    let name = call.method.name.clone();
    if !matches!(name.as_str(), "compareTo" | "compare") {
        return None;
    }
    let owner = if call.method.is_static {
        call.declaring.clone()
    } else {
        written_owner(context, method.own, node).unwrap_or_else(|| call.declaring.clone())
    };
    let owner = if concrete(context, &call) {
        call.declaring.clone()
    } else {
        owner
    };
    let objects = |kind: &Type| is(&kind.erased(), OBJECT);
    let wanted = if name == "compareTo" { 1 } else { 2 };
    let shown = called(context, &owner, &name, &call.method.parameters);
    let comparator = |kind: &Type| is(&kind.erased(), "java.util.Comparator");
    Some(Comparison {
        jdk: call.declaring.starts_with("java.")
            && !interface(context, &call.declaring)
            && !call.method.parameters.iter().any(comparator),
        near: near(context, method.own, &owner, &shown),
        orders: !call.method.is_static
            && call.method.parameters.len() == wanted
            && call.method.parameters.iter().all(objects)
            && orders(context, &owner),
        shown,
    })
}

fn comparison(method: &Method, node: Node) -> Option<Comparison> {
    let context = method.context;
    let node = uncast(context, node);
    if !local(context, node) {
        return direct(method, node);
    }
    if primitive(context, node) != Some("int") {
        return None;
    }
    let only = |value: Node, _| direct(method, uncast(context, value)).is_some();
    if !held(context, node, 0, &only) {
        return None;
    }
    let store = stores(context, node, context.text(node)).into_iter().last()?;
    direct(
        method,
        uncast(context, side(store, "value").or_else(|| side(store, "right"))?),
    )
}

fn negated<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    let context = method.context;
    let operator = node.child_by_field_name("operator")?;
    if node.kind() != "unary_expression" || context.text(operator) != "-" {
        return None;
    }
    let comparison = comparison(method, side(node, "operand")?)?;
    if hardened() && comparison.jdk {
        return None;
    }
    let message = format!("{} negates the return value of {}", method.label, comparison.shown);
    let mut found = method.found(NEGATED, node, 2, message);
    found.place = Some(called_place(context, node, &comparison.shown));
    found.arguments.push(comparison.shown);
    Some(found)
}

fn specific<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    let context = method.context;
    let (left, right) = operation(context, node, "==").or_else(|| operation(context, node, "!="))?;
    let compared = |side: Node| {
        !matches!(
            unwrap(side).kind(),
            "array_access" | "field_access" | "object_creation_expression"
        )
    };
    if !compared(left) || !compared(right) {
        return None;
    }
    let (value, constant) = match (written(context, left), written(context, right)) {
        (None, Some(constant)) => (left, constant),
        (Some(constant), None) => (right, constant),
        _ => return None,
    };
    if constant == 0 {
        return None;
    }
    let comparison = comparison(method, value).filter(|one| one.orders)?;
    let message = format!(
        "Check to see if return value of {} is equal to {constant}",
        comparison.near
    );
    let mut found = method.found(SPECIFIC, node, 2, message);
    found.place = Some(called_place(context, node, &comparison.shown));
    found.arguments = vec![method.label.to_string(), comparison.shown, constant.to_string()];
    Some(found)
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    negated(method, node).or_else(|| specific(method, node))
}
