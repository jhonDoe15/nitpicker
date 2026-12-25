//! What the Checker Framework's flow graph adds around a node, shared by the nullness analyses that run on it:
//! the unboxing a place forces, and the exceptions a step can throw with the handlers they reach.
use super::super::Context;
use crate::engine::source::{named_children, parent};
use crate::java::flow::cfg::{self, unwrap};
pub(crate) use crate::java::helpers::arguments;
use crate::java::types::expr::Receiver;
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use tree_sitter::Node;

fn primitive(context: &Context, node: Node) -> bool {
    matches!(context.resolver.type_of(node), Some(Type::Primitive(_)))
}

pub fn boxed(context: &Context, node: Node) -> bool {
    if unwrap(node).kind() == "ternary_expression" {
        return conditional_boxed(context, unwrap(node)) == Some(true);
    }
    let name = match context.resolver.type_of(node) {
        Some(Type::Class(name, _)) => name,
        _ => return false,
    };
    matches!(
        name.as_str(),
        "java.lang.Integer"
            | "java.lang.Long"
            | "java.lang.Short"
            | "java.lang.Byte"
            | "java.lang.Character"
            | "java.lang.Boolean"
            | "java.lang.Float"
            | "java.lang.Double"
    )
}

fn primitive_name(kind: Option<Node>) -> bool {
    kind.is_some_and(|kind| matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type"))
}

/// Whether an expression has type `String`: `+` then joins text.
pub fn textual(context: &Context, node: Node) -> bool {
    context
        .resolver
        .type_of(node)
        .is_some_and(|kind| kind.name() == "java.lang.String")
}

/// Whether the place a boxed value is used in unboxes it: numeric and boolean operators, a comparison with a
/// primitive, an assignment, initializer, index or argument of primitive type, a `switch` selector. A cast or a
/// `return` unboxes too, but Error Prone reports the value from before.
/// Whether javac types the expression by a type variable or a captured wildcard, which the flow graph never unboxes
/// (`TypesUtils.isBoxedPrimitive` is false for them). `None` when the engine cannot tell.
pub fn variable_typed(context: &Context, node: Node) -> Option<bool> {
    let node = unwrap(node);
    match context.resolver.wildcards().type_of(node) {
        Some(Type::Bounded(..) | Type::Wildcard | Type::Variable(_)) => return Some(true),
        None => return None,
        Some(_) => {}
    }
    let generic = |kind: &Type| matches!(kind, Type::Variable(_));
    match node.kind() {
        "identifier" => match super::paths::name(context, node) {
            super::paths::Name::Local(_) => {
                let (holder, declarator) = match super::super::vars::named(context, node)? {
                    super::super::vars::Named::Variable(at) if at.kind() == "variable_declarator" => {
                        (parent(at)?, Some(at))
                    }
                    super::super::vars::Named::Variable(at) | super::super::vars::Named::Other(at) => (at, None),
                };
                if holder
                    .child_by_field_name("type")
                    .is_some_and(|kind| context.text(kind) == "var")
                {
                    return None;
                }
                context
                    .resolver
                    .generic_declared_type(holder, declarator)
                    .map(|kind| generic(&kind))
            }
            super::paths::Name::Field(_, field) => (!generic(&field.generic)).then_some(false),
            super::paths::Name::Unknown => None,
        },
        "field_access" => field_of(context, node).and_then(|(_, field, _)| (!generic(&field.generic)).then_some(false)),
        "method_invocation" => {
            let call = context.resolver.resolve_call(node)?;
            match &call.method.generic_returns {
                Type::Variable(name) if call.method.type_parameters.contains(name) => None,
                Type::Variable(_) => node
                    .child_by_field_name("object")
                    .is_some_and(|object| concrete(context, object))
                    .then_some(false),
                _ => Some(false),
            }
        }
        "cast_expression" => node
            .child_by_field_name("type")
            .and_then(|kind| context.resolver.generic_type_node(kind))
            .map(|kind| generic(&kind)),
        "object_creation_expression" | "string_literal" => Some(false),
        "ternary_expression" => {
            conditional_primitive(context, node)?;
            let arms = [
                node.child_by_field_name("consequence")?,
                node.child_by_field_name("alternative")?,
            ]
            .map(unwrap);
            let plain = |arm: Node| {
                arm.kind() == "null_literal"
                    || matches!(context.resolver.type_of(arm), Some(Type::Primitive(_)))
                    || variable_typed(context, arm) == Some(false)
            };
            arms.into_iter().all(plain).then_some(false)
        }
        _ => None,
    }
}

/// Whether a receiver's type arguments name no type variable or wildcard, so a class type variable of the call's
/// result stands for a written type. The model keeps a wildcard's bound only, so a field whose type arguments hold a
/// boxed type (which `? extends` of a final class would also give) does not count; a local's written type shows it.
fn concrete(context: &Context, receiver: Node) -> bool {
    let receiver = unwrap(receiver);
    let (declared, written) = match receiver.kind() {
        "identifier" => match super::paths::name(context, receiver) {
            super::paths::Name::Local(_) => {
                let (holder, declarator) = match super::super::vars::named(context, receiver) {
                    Some(super::super::vars::Named::Variable(at)) if at.kind() == "variable_declarator" => {
                        match parent(at) {
                            Some(holder) => (holder, Some(at)),
                            None => return false,
                        }
                    }
                    Some(super::super::vars::Named::Variable(at) | super::super::vars::Named::Other(at)) => (at, None),
                    None => return false,
                };
                let text = holder
                    .child_by_field_name("type")
                    .map(|kind| context.text(kind))
                    .unwrap_or("var");
                (
                    context.resolver.generic_declared_type(holder, declarator),
                    !text.contains('?') && text != "var",
                )
            }
            super::paths::Name::Field(_, field) => (Some(field.generic.clone()), false),
            super::paths::Name::Unknown => (None, false),
        },
        "field_access" => (
            field_of(context, receiver).map(|(_, field, _)| field.generic.clone()),
            false,
        ),
        _ => (None, false),
    };
    fn open(kind: &Type, written: bool) -> bool {
        match kind {
            Type::Variable(_) | Type::Wildcard | Type::Bounded(..) => true,
            Type::Class(_, arguments) => arguments
                .iter()
                .any(|argument| !written && primitive_kind(argument).is_some() || open(argument, written)),
            Type::Array(element) => open(element, written),
            _ => false,
        }
    }
    declared.is_some_and(|kind| matches!(kind, Type::Class(..)) && !open(&kind, written))
}

fn unboxed_raw(context: &Context, node: Node) -> bool {
    if node.kind() == "parenthesized_expression"
        && parent(node).is_none_or(|around| !matches!(around.kind(), "unary_expression" | "update_expression"))
    {
        return false;
    }
    let mut node = node;
    while let Some(around) = parent(node).filter(|around| around.kind() == "parenthesized_expression") {
        node = around;
    }
    let Some(above) = parent(node) else { return false };
    let field = |name: &str| above.child_by_field_name(name);
    let operator = field("operator").map(|operator| operator.kind());
    let used = match above.kind() {
        "binary_expression" if matches!(operator, Some("&&" | "||")) => false,
        "binary_expression" if matches!(operator, Some("==" | "!=")) => {
            let other = if field("left") == Some(node) {
                field("right")
            } else {
                field("left")
            };
            other.is_some_and(|other| primitive(context, other))
        }
        "binary_expression" if operator == Some("+") => !textual(context, above),
        "binary_expression" => true,
        "unary_expression" | "update_expression" => true,
        "ternary_expression" => field("condition") != Some(node) && arms_unboxed(context, above) == Some(true),
        "assignment_expression" if operator == Some("=") => {
            field("right") == Some(node) && field("left").is_some_and(|left| primitive(context, left))
        }
        "assignment_expression" => field("left")
            .and_then(|left| context.resolver.type_of(left))
            .is_none_or(|kind| kind.name() != "java.lang.String"),
        "variable_declarator" => {
            let declared = parent(above).and_then(|declaration| declaration.child_by_field_name("type"));
            field("value") == Some(node) && field("dimensions").is_none() && primitive_name(declared)
        }
        "array_access" => field("index") == Some(node),
        "dimensions_expr" => true,
        "assert_statement" => {
            crate::engine::source::named_children(above)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))
                == Some(node)
        }
        "argument_list" => {
            let Some(call) = parent(above) else { return false };
            let at = arguments(call).iter().position(|actual| *actual == node);
            let formals = context
                .resolver
                .call_formals(call)
                .map(|(call, _)| call.method.parameters.clone());
            let Some((at, formals)) = at.zip(formals) else {
                return false;
            };
            let last = at + 1 >= formals.len();
            match formals.get(at.min(formals.len().saturating_sub(1))) {
                Some(Type::Primitive(_)) => true,
                Some(Type::Array(element))
                    if last && !matches!(context.resolver.type_of(node), Some(Type::Array(_))) =>
                {
                    matches!(**element, Type::Primitive(_))
                }
                _ => false,
            }
        }
        _ => false,
    };
    used && boxed(context, node)
}

/// Whether the place unboxes the value.
pub fn unboxed_place(context: &Context, node: Node) -> bool {
    unboxed_raw(context, node)
}

/// Whether the engine cannot tell if the place unboxes the value.
pub fn unboxed_unsure(context: &Context, node: Node) -> bool {
    let mut place = node;
    while let Some(around) = parent(place).filter(|around| around.kind() == "parenthesized_expression") {
        place = around;
    }
    let arm = parent(place).filter(|around| {
        around.kind() == "ternary_expression" && around.child_by_field_name("condition") != Some(place)
    });
    arm.is_some_and(|ternary| arms_unboxed(context, ternary).is_none()) && boxed(context, node)
}

/// How javac types an arm or a `?:` (`condType` of a standalone conditional): `null`, a primitive, a boxed type, or
/// another reference.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Null,
    Primitive(&'static str),
    Boxed(&'static str),
    Reference,
}

fn arm_kind(context: &Context, arm: Node) -> Option<Kind> {
    let arm = unwrap(arm);
    if arm.kind() == "null_literal" {
        return Some(Kind::Null);
    }
    if arm.kind() == "ternary_expression" {
        return conditional_kind(context, arm);
    }
    if !numeric_arm(context, arm)? {
        return Some(Kind::Reference);
    }
    Some(match context.resolver.type_of(arm)? {
        Type::Primitive(name) => Kind::Primitive(primitive_kind(&Type::Primitive(name))?),
        kind => Kind::Boxed(primitive_kind(&kind)?),
    })
}

/// A standalone `?:` (javac's `isBooleanOrNumeric`, where a `null` arm counts) has the type `condType` gives it: the
/// shared type of two arms of one type, the boxed type of the other arm next to `null`, else the unboxed primitive.
/// With any other reference arm it is a reference conditional.
fn conditional_kind(context: &Context, ternary: Node) -> Option<Kind> {
    let arms = [
        ternary.child_by_field_name("consequence")?,
        ternary.child_by_field_name("alternative")?,
    ];
    let kinds = [arm_kind(context, arms[0]), arm_kind(context, arms[1])];
    let nested_boxed = arms
        .iter()
        .zip(kinds)
        .any(|(arm, kind)| unwrap(*arm).kind() == "ternary_expression" && matches!(kind, Some(Kind::Boxed(_))));
    if nested_boxed
        && kinds
            .iter()
            .any(|kind| matches!(kind, Some(Kind::Primitive(_) | Kind::Boxed(_))))
        && kinds[0] != kinds[1]
    {
        return None;
    }
    if kinds.contains(&Some(Kind::Reference)) {
        let hidden = arms.iter().zip(kinds).any(|(arm, kind)| {
            kind == Some(Kind::Reference)
                && context
                    .resolver
                    .type_of(unwrap(*arm))
                    .as_ref()
                    .and_then(primitive_kind)
                    .is_some()
        });
        return if hidden { None } else { Some(Kind::Reference) };
    }
    let unboxed = |kind: Kind| match kind {
        Kind::Primitive(name) | Kind::Boxed(name) => Some(name),
        _ => None,
    };
    Some(match (kinds[0]?, kinds[1]?) {
        (Kind::Null, Kind::Null) => Kind::Null,
        (Kind::Null, other) | (other, Kind::Null) => Kind::Boxed(unboxed(other)?),
        (left, right) if left == right => left,
        (left, right) => {
            let (left, right) = (unboxed(left)?, unboxed(right)?);
            if (left == "boolean") != (right == "boolean") {
                return None;
            }
            Kind::Primitive(if left == "boolean" { "boolean" } else { "numeric" })
        }
    })
}

/// Whether javac types a `?:` as a primitive. `None` when the engine cannot tell.
pub fn conditional_primitive(context: &Context, ternary: Node) -> Option<bool> {
    Some(matches!(conditional_kind(context, ternary)?, Kind::Primitive(_)))
}

/// Whether the flow graph unboxes the arms of a `?:`: a numeric primitive conditional. The Checker Framework leaves
/// the arms of a `boolean` one as they are.
fn arms_unboxed(context: &Context, ternary: Node) -> Option<bool> {
    Some(matches!(conditional_kind(context, ternary)?, Kind::Primitive(name) if name != "boolean"))
}

/// Whether javac types a `?:` as `boolean`.
pub fn boolean_conditional(context: &Context, ternary: Node) -> bool {
    conditional_kind(context, ternary) == Some(Kind::Primitive("boolean"))
}

/// Whether the place a primitive value goes to boxes it (a reference variable or target), `Some(false)` where it stays
/// primitive, `None` when the engine cannot tell (in parentheses, which Error Prone answers apart from the boxing).
pub fn reference_target(context: &Context, node: Node) -> Option<bool> {
    if parent(node)?.kind() == "parenthesized_expression" {
        return None;
    }
    let mut place = node;
    while let Some(around) = parent(place).filter(|around| around.kind() == "parenthesized_expression") {
        place = around;
    }
    let above = parent(place)?;
    let field = |name: &str| above.child_by_field_name(name);
    match above.kind() {
        "variable_declarator" if field("value") == Some(place) && field("dimensions").is_none() => {
            let declared = parent(above)?.child_by_field_name("type")?;
            Some(!(primitive_name(Some(declared)) || context.text(declared) == "var"))
        }
        "assignment_expression"
            if field("right") == Some(place) && field("operator").is_none_or(|operator| operator.kind() == "=") =>
        {
            match context.resolver.type_of(field("left")?)? {
                Type::Primitive(_) => Some(false),
                Type::Class(..) => Some(true),
                _ => None,
            }
        }
        "if_statement" | "while_statement" | "do_statement" | "for_statement" | "ternary_expression"
            if field("condition") == Some(place) =>
        {
            Some(false)
        }
        "binary_expression" if matches!(field("operator").map(|operator| operator.kind()), Some("&&" | "||")) => {
            Some(false)
        }
        "unary_expression" => Some(false),
        _ => None,
    }
}

/// Whether a reference `?:` has a boxed type.
fn conditional_boxed(context: &Context, ternary: Node) -> Option<bool> {
    Some(matches!(conditional_kind(context, ternary)?, Kind::Boxed(_)))
}

/// javac's `isBooleanOrNumeric` for an arm of `?:`: a primitive or boxed type that is not a type variable; a call by
/// the result type as a member of the receiver's type, so a method's own type variable is not one.
fn numeric_arm(context: &Context, arm: Node) -> Option<bool> {
    let arm = unwrap(arm);
    match arm.kind() {
        "null_literal" => Some(true),
        "string_literal" | "text_block" | "lambda_expression" | "method_reference" => Some(false),
        kind if kind.ends_with("_literal") || matches!(kind, "true" | "false") => Some(true),
        "ternary_expression" => {
            let both = [
                numeric_arm(context, arm.child_by_field_name("consequence")?),
                numeric_arm(context, arm.child_by_field_name("alternative")?),
            ];
            if both.contains(&Some(false)) {
                Some(false)
            } else if both.contains(&None) {
                None
            } else {
                Some(true)
            }
        }
        "switch_expression" => None,
        "method_invocation" => {
            let call = context.resolver.resolve_call(arm)?;
            match &call.method.generic_returns {
                Type::Variable(name) if call.method.type_parameters.contains(name) => Some(false),
                Type::Variable(_) => {
                    if !concrete(context, arm.child_by_field_name("object")?) {
                        return None;
                    }
                    match context.resolver.wildcards().type_of(arm)? {
                        Type::Class(..) | Type::Primitive(_) => Some(
                            context
                                .resolver
                                .type_of(arm)
                                .as_ref()
                                .and_then(primitive_kind)
                                .is_some(),
                        ),
                        _ => Some(false),
                    }
                }
                returned => {
                    let boxed = matches!(returned, Type::Class(..)) && primitive_kind(returned).is_some();
                    if boxed
                        && arm
                            .child_by_field_name("object")
                            .is_some_and(|object| !concrete(context, object))
                    {
                        return None;
                    }
                    Some(primitive_kind(returned).is_some())
                }
            }
        }
        _ => match variable_typed(context, arm) {
            Some(true) => Some(false),
            typed => {
                let kind = context.resolver.type_of(arm)?;
                let numeric = primitive_kind(&kind).is_some();
                if typed.is_none() && matches!(kind, Type::Class(..)) && numeric {
                    None
                } else {
                    Some(numeric)
                }
            }
        },
    }
}

/// The primitive a type is or unboxes to.
fn primitive_kind(kind: &Type) -> Option<&'static str> {
    match kind {
        Type::Primitive(name) => Some(name),
        Type::Class(name, _) => match name.as_str() {
            "java.lang.Integer" => Some("int"),
            "java.lang.Long" => Some("long"),
            "java.lang.Short" => Some("short"),
            "java.lang.Byte" => Some("byte"),
            "java.lang.Character" => Some("char"),
            "java.lang.Boolean" => Some("boolean"),
            "java.lang.Float" => Some("float"),
            "java.lang.Double" => Some("double"),
            _ => None,
        },
        _ => None,
    }
}

/// The condition of an `if`, a loop or `?:` itself, not an operand of `&&`, `||` or `!` inside it.
pub fn condition(node: Node) -> bool {
    let mut place = node;
    while let Some(around) = parent(place).filter(|around| around.kind() == "parenthesized_expression") {
        place = around;
    }
    parent(place).is_some_and(|around| {
        matches!(
            around.kind(),
            "if_statement" | "while_statement" | "do_statement" | "for_statement" | "ternary_expression"
        ) && around.child_by_field_name("condition") == Some(place)
    })
}

/// Whether a boxed value is unboxed where it is used, also by a cast or a `return` to a primitive type.
fn unboxing(context: &Context, node: Node) -> bool {
    if unboxed_place(context, node) {
        return true;
    }
    let Some(above) = parent(node) else { return false };
    let primitive_result = match above.kind() {
        "cast_expression" => {
            above.child_by_field_name("value") == Some(node) && primitive_name(above.child_by_field_name("type"))
        }
        "return_statement" => {
            let method =
                crate::engine::source::ancestor(above, &["lambda_expression", "method_declaration", "class_body"]);
            let method = method.filter(|method| {
                method.kind() == "method_declaration" && method.child_by_field_name("dimensions").is_none()
            });
            primitive_name(method.and_then(|method| method.child_by_field_name("type")))
        }
        _ => false,
    };
    primitive_result && boxed(context, node)
}

/// The selector inside the parentheses of a `switch`: the flow graph unboxes it there when its type is a boxed
/// primitive (`selected`), also with `case null`. Any other selector, also one matched against type patterns, keeps its
/// value.
pub fn selector(node: Node) -> bool {
    if node.kind() == "parenthesized_expression" {
        return false;
    }
    let mut place = node;
    while let Some(around) = parent(place).filter(|around| around.kind() == "parenthesized_expression") {
        place = around;
    }
    parent(place).is_some_and(|switch| {
        matches!(switch.kind(), "switch_expression" | "switch_statement")
            && switch.child_by_field_name("condition") == Some(place)
    })
}

/// A selector the flow graph unboxes, so it is non-null from there on.
pub fn selected(context: &Context, node: Node) -> bool {
    selector(node) && boxed(context, node)
}

/// A name of a class or a package, such as `java.util.Objects` or its `java.util` in `java.util.Objects.equals(..)`:
/// not a value, so not a node of the flow graph.
pub fn type_name(context: &Context, node: Node) -> bool {
    if !matches!(node.kind(), "identifier" | "field_access") {
        return false;
    }
    let mut place = node;
    loop {
        if matches!(context.resolver.receiver(place), Some(Receiver::Static(_))) {
            return true;
        }
        match parent(place) {
            Some(around) if around.kind() == "field_access" && around.child_by_field_name("object") == Some(place) => {
                place = around
            }
            _ => return false,
        }
    }
}

/// The field a field access reads, and whether it goes through a type name.
pub fn field_of<'a>(context: &Context<'a>, access: Node) -> Option<(&'a ClassInfo, &'a Field, bool)> {
    let resolver = context.resolver;
    let name = context.text(access.child_by_field_name("field")?);
    match resolver.receiver(access.child_by_field_name("object")?)? {
        Receiver::Static(owner) => resolver
            .index
            .field(&owner, name)
            .map(|(class, field)| (class, field, true)),
        Receiver::Value(Type::Class(owner, _)) => resolver
            .index
            .field(&owner, name)
            .map(|(class, field)| (class, field, false)),
        Receiver::Value(_) => None,
    }
}

/// Whether a field access reads a static field or goes through a type name: nothing is dereferenced then.
pub fn field_fixed(context: &Context, access: Node) -> bool {
    match field_of(context, access) {
        Some((_, field, fixed)) => fixed || field.flags & flag::STATIC != 0,
        None => access
            .child_by_field_name("object")
            .is_none_or(|object| !matches!(context.resolver.receiver(object), Some(Receiver::Value(_)))),
    }
}

/// The exception types a step can throw, as the Checker Framework's flow graph has them: declared exceptions and the
/// unchecked roots for a call, a null pointer exception for a dereference (not for a read through `this`), also an
/// index error for an array element, a negative size or out of memory for array creation, an arithmetic exception for
/// integral division. Unboxing carries the unchecked roots, so a handler for `Error` or `Throwable` is live after it.
pub fn thrown(context: &Context, node: Node) -> Vec<String> {
    let resolver = context.resolver;
    let unchecked = || vec!["java.lang.RuntimeException".to_string(), "java.lang.Error".to_string()];
    let null_pointer = "java.lang.NullPointerException".to_string();
    let integral_division = node.kind() == "binary_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|operator| matches!(operator.kind(), "/" | "%"))
        && resolver
            .type_of(node)
            .is_some_and(|kind| matches!(kind.name().as_str(), "int" | "long" | "short" | "byte" | "char"));
    if unboxing(context, node) {
        return unchecked();
    }
    if integral_division {
        return vec!["java.lang.ArithmeticException".to_string()];
    }
    if node.kind() == "array_creation_expression" {
        return vec![
            "java.lang.NegativeArraySizeException".to_string(),
            "java.lang.OutOfMemoryError".to_string(),
        ];
    }
    match node.kind() {
        "method_invocation" | "object_creation_expression" | "explicit_constructor_invocation" => {
            match resolver.call_formals(node) {
                Some((call, _)) => {
                    let named = |kind: &Type| match kind {
                        Type::Class(name, _) if name != "?" => Some(name.clone()),
                        _ => None,
                    };
                    let mut all: Vec<String> = call.method.throws.iter().filter_map(named).collect();
                    all.extend(unchecked());
                    all
                }
                None => unchecked(),
            }
        }
        "field_access"
            if !field_fixed(context, node)
                && node
                    .child_by_field_name("object")
                    .is_none_or(|object| unwrap(object).kind() != "this") =>
        {
            vec![null_pointer]
        }
        "array_access" => vec![null_pointer, "java.lang.ArrayIndexOutOfBoundsException".to_string()],
        "cast_expression" => vec!["java.lang.ClassCastException".to_string()],
        "throw_statement" => {
            let value = named_children(node)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"));
            let kind = value.and_then(|value| resolver.type_of(value)).map(|kind| kind.name());
            vec![kind.unwrap_or_else(|| "java.lang.Throwable".to_string())]
        }
        _ => Vec::new(),
    }
}

/// The handler blocks an exception of one of these types can reach: in each enclosing `try`, a handler that surely
/// catches it ends the search, one that may catch it does not.
pub fn landings(context: &Context, frames: &[Vec<cfg::Catch>], thrown: &[String]) -> Vec<usize> {
    let resolver = context.resolver;
    let mut found = Vec::new();
    for exception in thrown {
        'frames: for frame in frames {
            for handler in frame {
                if handler.types.is_empty() {
                    found.push(handler.block);
                    break 'frames;
                }
                for written in &handler.types {
                    let Some(caught) = resolver.type_node(*written).map(|kind| kind.name()) else {
                        found.push(handler.block);
                        continue;
                    };
                    if resolver.index.is_subtype(exception, &caught) {
                        found.push(handler.block);
                        break 'frames;
                    }
                    if resolver.index.is_subtype(&caught, exception) {
                        found.push(handler.block);
                    }
                }
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// Whether a handler can catch an unchecked exception (a `finally`, or a type related to `RuntimeException` or
/// `Error`). The Checker Framework's graph throws those from steps the engine does not model one by one (class name
/// reads, boxing and unboxing, the iterator of an enhanced `for`, `assert`, ...), each with the store before it, so
/// such a handler may be reached from any step of its `try` and what it starts from is not sure.
pub fn broad(context: &Context, handler: &cfg::Catch) -> bool {
    let index = context.resolver.index;
    handler.types.is_empty()
        || handler.types.iter().any(
            |written| match context.resolver.type_node(*written).map(|kind| kind.name()) {
                None => true,
                Some(caught) => ["java.lang.RuntimeException", "java.lang.Error"]
                    .iter()
                    .any(|root| index.is_subtype(root, &caught) || index.is_subtype(&caught, root)),
            },
        )
}
