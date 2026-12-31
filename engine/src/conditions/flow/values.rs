//! What a statement says about values once it ran: an assignment sets one, and a precondition would have thrown.
use super::arms::is_simple_subject;
use super::names::is_integer_type;
use super::{Flow, Scope};
use crate::conditions::facts::Fact;
use crate::conditions::node::{Node, Tree, binary, literal, value_equal};
use std::rc::Rc;

pub fn is_plain_literal(node: &Node) -> bool {
    if node.is("unary") {
        return node.value_is("-") && node.first().is_literal("number");
    }
    node.is("literal")
        && matches!(
            node.literal,
            Some("number" | "string" | "char" | "boolean" | "null" | "enum")
        )
}

/// The target and value of a declaration or a plain assignment.
fn assignment(node: &Node) -> Option<(&Tree, &Tree)> {
    if node.is("declare") {
        return Some((node.children.get(1)?, node.children.get(2)?));
    }
    let assign = node.children.first().filter(|_| node.is("evaluate"))?;
    if !assign.is("assign") || !assign.value_is("=") {
        return None;
    }
    Some((assign.children.first()?, assign.children.get(1)?))
}

/// Whether the name has a type whose values copy exactly.
fn is_exact(name: &Node, scope: &Scope) -> bool {
    let of = name.value.as_ref().and_then(|name| scope.types.get(name));
    of.is_some_and(|of| {
        matches!(&**of, "String" | "boolean" | "Boolean" | "char" | "Character" | "Char") || is_integer_type(of)
    })
}

fn assigned(node: &Tree, flow: &Flow) -> Option<Rc<Fact>> {
    let (target, value) = assignment(node).filter(|(target, _)| target.is_bound())?;
    let is_copy = || {
        let differs = value.is_bound() && value.value != target.value;
        differs && is_exact(target, &flow.scope) && is_exact(value, &flow.scope)
    };
    if !is_plain_literal(value) && !is_copy() {
        return None;
    }
    let reason = || {
        format!(
            "`{}` is set to `{}` on line {}",
            target.source(),
            value.source(),
            node.line()
        )
    };
    flow.fact(&value_equal(target, value), true, reason)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Guarantee {
    Condition,
    NotNull,
}

fn library_guarantee(owner: &str, method: &str) -> Option<Guarantee> {
    match (owner, method) {
        ("java.util.Objects", "requireNonNull")
        | ("com.google.common.base.Preconditions", "checkNotNull")
        | (
            "org.springframework.util.Assert"
            | "org.apache.commons.lang3.Validate"
            | "org.apache.commons.lang.Validate",
            "notNull",
        ) => Some(Guarantee::NotNull),
        ("com.google.common.base.Preconditions", "checkArgument" | "checkState")
        | ("org.springframework.util.Assert", "isTrue" | "state")
        | ("org.apache.commons.lang3.Validate" | "org.apache.commons.lang.Validate", "isTrue") => {
            Some(Guarantee::Condition)
        }
        _ => None,
    }
}

/// What a call to the name guarantees, and whether only an assertion does.
fn named_guarantee(callee: &Node, scope: &Scope) -> Option<(Guarantee, bool)> {
    let value = callee
        .value
        .as_deref()
        .expect("condition tree: a called name has a value");
    let library = value
        .rsplit_once('.')
        .and_then(|(owner, method)| library_guarantee(owner, method));
    if let Some(kind) = library {
        return Some((kind, false));
    }
    if !scope.kotlin || scope.shadowed.contains(callee.or_text(value)) {
        return None;
    }
    match value {
        "#require()" | "#check()" => Some((Guarantee::Condition, false)),
        "#requireNotNull()" | "#checkNotNull()" => Some((Guarantee::NotNull, false)),
        "#assert()" => Some((Guarantee::Condition, true)),
        _ => None,
    }
}

fn guarantee_of(callee: &Node, scope: &Scope) -> Option<(Guarantee, bool)> {
    if callee.is("name") {
        return named_guarantee(callee, scope);
    }
    let owner = callee.children.first().filter(|_| callee.is("member"))?;
    let kind = library_guarantee(
        owner.value.as_deref().filter(|_| owner.is("name"))?,
        callee.value.as_deref()?,
    )?;
    Some((kind, false))
}

fn precondition(node: &Tree, flow: &Flow) -> Option<Rc<Fact>> {
    let (argument, kind, assertion) = if node.is_statement("assert") {
        (node.children.first()?, Guarantee::Condition, true)
    } else {
        let call = node
            .children
            .first()
            .filter(|call| node.is("evaluate") && call.is("call"))?;
        let (kind, assertion) = guarantee_of(call.first(), &flow.scope)?;
        (call.children.get(1)?, kind, assertion)
    };
    let stated = match kind {
        Guarantee::Condition => argument.clone(),
        Guarantee::NotNull if is_simple_subject(argument) => {
            Tree::new(binary("!=", argument, &Tree::new(literal("null", "null"))))
        }
        Guarantee::NotNull => return None,
    };
    let reason = || {
        let line = node.line();
        if assertion {
            format!("the assert on line {line} already states this, and assertions may be off at run time")
        } else {
            format!("line {line} throws unless `{}`", stated.source())
        }
    };
    let mut known = flow.fact(&stated, true, reason)?;
    Rc::get_mut(&mut known).expect("a new fact").assertion = assertion;
    Some(known)
}

pub fn statement_facts(node: &Tree, flow: &Flow) -> impl Iterator<Item = Rc<Fact>> {
    assigned(node, flow).into_iter().chain(precondition(node, flow))
}
