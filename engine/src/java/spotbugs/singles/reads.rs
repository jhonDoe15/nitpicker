//! Four small detectors about one call or creation, measured on test code:
//! - RV_DONT_JUST_NULL_CHECK_READLINE (BadUseOfReturnValue), priority 2: a `readLine()` that returns `String` of a
//!   class of the JDK, not `LineNumberReader` nor an interface, compared with `null` at once. Once per method.
//! - RU_INVOKE_RUN (FindRunInvocations): `run()` on a `java.lang.Thread`, priority 2, or on a subclass, also `this`, priority 1; a
//!   call on `super` does not count. Once per method.
//! - ICAST_INT_2_LONG_AS_INSTANT (IntCast2LongAsInstant): an `int` widened to the `long` of `new java.util.Date(long)` or
//!   `new java.sql.Date(long)`. Priority 1 for a product with the constant 1000, else 2. Once per line.
//! - ISC_INSTANTIATE_STATIC_CLASS (InstantiateStaticClass), priority 3: see `statics`.
use super::super::dumb::calls::reads::read_line;
use super::super::dumb::numbers::source::{Source, source};
use super::super::dumb::numbers::values::{fixed_local, local, local_value, operator, primitive, whole};
use super::super::idioms::called;
use super::super::{Context, place};
use super::{Method, Single, side};
use crate::engine::source::named_children;
use crate::java::helpers::arguments;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const READ: &str = "RV_DONT_JUST_NULL_CHECK_READLINE";
pub const RUN: &str = "RU_INVOKE_RUN";
pub const INSTANT: &str = "ICAST_INT_2_LONG_AS_INSTANT";
const COUNTING: &str = "java.io.LineNumberReader";
const THREAD: &str = "java.lang.Thread";
const DATES: &[&str] = &["java.util.Date", "java.sql.Date"];
const SECOND: i64 = 1000;

pub fn read<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    if node.kind() != "binary_expression" || !matches!(operator(context, node), "==" | "!=") {
        return None;
    }
    let (left, right) = (side(node, "left")?, side(node, "right")?);
    let call = match (left.kind(), right.kind()) {
        (_, "null_literal") => left,
        _ => return None,
    };
    let owner = read_line(context, call).then(|| context.resolver.resolve_call(call)).flatten()?;
    let interface = context
        .resolver
        .index
        .get(&owner.receiver.erased().name())
        .is_some_and(|class| class.is_interface);
    let class = owner.receiver.erased().name();
    let judged = (class.starts_with("java.") || class.starts_with("javax.")) && class != COUNTING;
    (judged && !interface).then(|| Single {
        pattern: READ,
        line: method.after(node),
        node,
        priority: 2,
        message: format!("{label} discards result of readLine after checking if it is non-null"),
        place: place::function(label),
        arguments: vec![label.to_string()],
    })
}

pub fn run<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    let named = node.kind() == "method_invocation"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "run")
        && arguments(node).is_empty();
    let call = named.then(|| context.resolver.resolve_call(node)).flatten()?;
    let object = node.child_by_field_name("object").map(unwrap);
    if crate::engine::source::children(node).iter().any(|part| part.kind() == "super") {
        return None;
    }
    let owner = object.map_or_else(|| call.declaring.clone(), |_| call.receiver.erased().name());
    let own = object.is_none_or(|object| {
        object.kind() == "object_creation_expression"
            && named_children(object).iter().any(|part| part.kind() == "class_body")
    });
    let priority = match owner == THREAD {
        true if !own => 2,
        true => 1,
        false if context.resolver.index.is_subtype(&owner, THREAD) => 1,
        false => return None,
    };
    Some(Single {
        pattern: RUN,
        line: method.called(node),
        node,
        priority,
        message: format!("{label} explicitly invokes run on a thread (did you mean to start it instead?)"),
        place: place::function(label),
        arguments: vec![label.to_string()],
    })
}

/// The `int` a `long` value was widened from, looking through a local that only holds it.
fn widened<'a>(context: &Context, node: Node<'a>, depth: usize) -> Option<Node<'a>> {
    let node = unwrap(node);
    if depth > 4 || whole(context, node).is_some() {
        return None;
    }
    let kind = primitive(context, node)?;
    if matches!(kind, "int" | "short" | "char") {
        return (node.kind() != "ternary_expression").then_some(node);
    }
    if kind != "long" {
        return None;
    }
    if node.kind() == "cast_expression" {
        return widened(context, side(node, "value")?, depth + 1);
    }
    widened(context, local_value(context, node).filter(|_| local(context, node))?, depth + 1)
}

fn seconds(context: &Context, node: Node) -> bool {
    node.kind() == "binary_expression"
        && operator(context, node) == "*"
        && ["left", "right"].iter().any(|part| {
            side(node, part).is_some_and(|part| {
                whole(context, part) == Some(SECOND)
                    && (!local(context, part) || fixed_local(context, part).is_some())
            })
        })
}

pub fn instant<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    if node.kind() != "object_creation_expression" {
        return None;
    }
    let [given] = arguments(node)[..] else { return None };
    let class = context.resolver.type_of(node)?.erased().name();
    if !DATES.contains(&class.as_str()) || named_children(node).iter().any(|part| part.kind() == "class_body") {
        return None;
    }
    let value = widened(context, given, 0)?;
    let multiplied = value.kind() != "identifier" && seconds(context, value) && {
        let direct = unwrap(given);
        !local(context, direct)
    };
    let keeper = called(context, &class, "<init>", &[Type::Primitive("long")]);
    let place = match source(context, given, 0) {
        Source::Local(name) => place::variable(&keeper, &name),
        Source::Field(class, name) => place::member(context, &class, &name),
        _ => place::function(&keeper),
    };
    Some(Single {
        pattern: INSTANT,
        line: method.after(node),
        node,
        priority: if multiplied { 1 } else { 2 },
        message: format!("int converted to long and passed as absolute time to {keeper} in {label}"),
        place,
        arguments: vec![keeper, label.to_string()],
    })
}
