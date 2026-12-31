//! Two detectors about classes, both priority 3 and once per line, measured on test code:
//! - ISC_INSTANTIATE_STATIC_CLASS (InstantiateStaticClass): `new C()` on a class of the run that directly extends `Object`,
//!   implements nothing, has at least one static field, method or initializer and no instance ones, and no constructor
//!   with parameters; not on an inner or local class, not in the static initializer of the class itself, and not on a
//!   class with a lambda, which becomes a method.
//! - SIO_SUPERFLUOUS_INSTANCEOF (SuperfluousInstanceOf): `x instanceof T` where `x` is `this`, a parameter or a local
//!   variable declared with a subtype of T.
use super::super::casts::subtype;
use super::super::dumb::numbers::source::{Source, compared_source};
use super::super::dumb::numbers::values::local;
use super::super::place;
use super::{Method, Single, side};
use crate::engine::source::{children, walk};
use crate::java::helpers::{class_body, has_modifier};
use crate::java::types::expr::unwrap;
use crate::java::types::model::{OBJECT, Type, flag};
use tree_sitter::Node;

pub const STATIC: &str = "ISC_INSTANTIATE_STATIC_CLASS";
pub const SURE: &str = "SIO_SUPERFLUOUS_INSTANCEOF";

fn only_static(method: &Method, class: &str) -> Option<bool> {
    let context = method.context;
    let info = context.resolver.index.get(class)?;
    let plain = info.flags & flag::SOURCE != 0
        && !info.is_interface
        && info.interfaces.is_empty()
        && info.superclass.as_deref().is_none_or(|above| above == OBJECT);
    let statics = info.fields.iter().all(|field| field.flags & flag::STATIC != 0)
        && info.methods.iter().all(|method| {
            if method.name == "<init>" {
                method.parameters.is_empty()
            } else {
                method.is_static
            }
        });
    if !plain || !statics {
        return Some(false);
    }
    let mut some = !info.fields.is_empty() || info.methods.iter().any(|method| method.name != "<init>");
    if let Some(declared) = context.classes.get(class) {
        let nested = crate::engine::source::parent(*declared).is_some_and(|around| around.kind() != "program");
        if nested && !has_modifier(*declared, "static") {
            return Some(false);
        }
        let mut lambda = false;
        walk(*declared, |node| lambda |= node.kind() == "lambda_expression");
        if lambda {
            return Some(false);
        }
        some |= class_body(*declared)
            .map_or_default(children)
            .iter()
            .any(|part| part.kind() == "static_initializer");
    }
    Some(some)
}

pub fn statics<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    if node.kind() != "object_creation_expression"
        || children(node).iter().any(|part| part.kind() == "class_body")
        || !crate::java::helpers::arguments(node).is_empty()
    {
        return None;
    }
    let class = context.resolver.type_of(node)?.erased().name();
    if class == method.own && method.name() == Some("<clinit>") || !only_static(method, &class)? {
        return None;
    }
    Some(Single {
        pattern: STATIC,
        line: context.line(node),
        node,
        priority: 3,
        message: format!("{label} needlessly instantiates a class that only supplies static methods"),
        place: place::function(label),
        arguments: vec![label.to_string()],
    })
}

/// The variable tested, past parentheses and casts to a wider type, which javac drops.
fn variable<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Node<'a>> {
    let context = method.context;
    let node = unwrap(node);
    if node.kind() == "cast_expression" {
        let value = side(node, "value")?;
        let (from, to) = (context.resolver.type_of(value)?, context.resolver.type_of(node)?);
        return subtype(context, &from.erased(), &to.erased())
            .then(|| variable(method, value))
            .flatten();
    }
    let own = node.kind() == "this"
        || local(context, node) && matches!(compared_source(context, node), Source::Local(_) | Source::Other);
    own.then_some(node)
}

pub fn sure<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    if node.kind() != "instanceof_expression" {
        return None;
    }
    let tested = variable(method, side(node, "left")?)?;
    let written = node.child_by_field_name("right").or_else(|| {
        node.child_by_field_name("pattern")
            .and_then(|pattern| crate::engine::source::named_children(pattern).into_iter().next())
    })?;
    let target = context.resolver.type_node(written)?.erased();
    let kind = context.resolver.type_of(tested)?;
    let held = kind.erased();
    let classes = matches!((&held, &target), (Type::Class(..), Type::Class(..)));
    (classes && subtype(context, &held, &target)).then(|| Single {
        pattern: SURE,
        line: method.after(node),
        node,
        priority: 3,
        message: format!(
            "{label} does an unnecessary type check using instanceof operator when it can be determined statically"
        ),
        place: place::function(label),
        arguments: vec![label.to_string()],
    })
}
