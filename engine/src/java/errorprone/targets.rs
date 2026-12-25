//! Checks that ask what type the place of an expression wants.
use super::Context;
use super::fixes::Fix;
use super::values::value_name;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::parent;
use crate::java::types::expr::{Binding, Receiver};
use crate::java::types::model::Type;
use crate::java::types::model::mentions;
use tree_sitter::Node;

const BOOLEAN: &str = "java.lang.Boolean";

fn boolean() -> Option<Type> {
    Some(Type::Primitive("boolean"))
}

fn is_boolean(kind: &Option<Type>) -> bool {
    matches!(kind, Some(Type::Primitive("boolean")))
}

/// The type the place around an expression wants, as Error Prone's `TargetType` works it out.
pub fn target_type(context: &Context, expression: Node) -> Option<Type> {
    let mut inner = expression;
    let mut holder = parent(expression)?;
    while holder.kind() == "parenthesized_expression" {
        inner = holder;
        holder = parent(holder)?;
    }
    let field = |name: &str| holder.child_by_field_name(name) == Some(inner);
    let resolver = context.resolver;
    match holder.kind() {
        "if_statement" | "while_statement" | "do_statement" => boolean(),
        "for_statement" => field("condition").then(boolean).flatten(),
        "assert_statement" => {
            if holder.named_child(0) == Some(inner) {
                boolean()
            } else {
                Some(Type::class("java.lang.String"))
            }
        }
        "unary_expression" | "update_expression" => resolver.type_of(holder),
        "ternary_expression" if field("condition") => boolean(),
        "ternary_expression" => resolver.type_of(holder),
        "cast_expression" => {
            let written = holder.child_by_field_name("type")?;
            if written.kind() == "type_identifier"
                && crate::java::types::scope::type_parameter(context.file, written, context.text(written)).is_some()
            {
                return Some(Type::Variable(context.text(written).to_string()));
            }
            resolver.type_node(written)
        }
        "instanceof_expression" | "synchronized_statement" => Some(Type::class(crate::java::types::model::OBJECT)),
        "assignment_expression" if field("right") => {
            let left = resolver.type_of(holder.child_by_field_name("left")?);
            let operator = holder
                .child_by_field_name("operator")
                .map(|operator| context.text(operator));
            if operator == Some("=") {
                left
            } else {
                left.map(Type::unboxed_or_same)
            }
        }
        "binary_expression" => {
            let operator = context.text(holder.child_by_field_name("operator")?);
            let left = resolver.type_of(holder.child_by_field_name("left")?);
            let right = resolver.type_of(holder.child_by_field_name("right")?);
            let (own, other) = if field("left") { (left, right) } else { (right, left) };
            let string = |kind: &Option<Type>| kind.as_ref().is_some_and(|kind| kind.name() == "java.lang.String");
            match operator {
                "&&" | "||" => boolean(),
                "+" if string(&own) || string(&other) => Some(Type::class("java.lang.String")),
                "==" | "!=" => {
                    if is_boolean(&own) || is_boolean(&other) {
                        boolean()
                    } else {
                        own
                    }
                }
                _ => own.map(Type::unboxed_or_same),
            }
        }
        _ => resolver.expected(expression),
    }
}

/// `Boolean.TRUE` where `true` says the same.
pub fn boolean_literal(context: &Context, node: Node) {
    let (name, at) = match node.tag() {
        "field_access" => {
            let Some(object) = node.child_by_field_name("object") else {
                return;
            };
            let Some(field) = node.child_by_field_name("field") else {
                return;
            };
            let name = context.text(field);
            if !matches!(name, "TRUE" | "FALSE")
                || !matches!(context.resolver.receiver(object), Some(Receiver::Static(class)) if class == BOOLEAN)
            {
                return;
            }
            let dot = crate::engine::source::children(node)
                .into_iter()
                .rfind(|part| part.kind() == ".");
            (name, dot.map_or(node.start_byte(), |dot| dot.start_byte()))
        }
        "identifier" => {
            let name = context.text(node);
            let imported = context
                .resolver
                .scope
                .static_single
                .get(name)
                .is_some_and(|owners| owners.iter().any(|owner| owner == BOOLEAN));
            // The static import binds the name to the constant itself; only another variable of that name hides it.
            let shadowed = match context.resolver.binding(node, name) {
                Some(Binding::Field(_, owner, _)) => owner.name != BOOLEAN,
                Some(_) => true,
                None => context.resolver.is_variable(node, name),
            };
            if !matches!(name, "TRUE" | "FALSE") || !imported || !value_name(node) || shadowed {
                return;
            }
            (name, node.start_byte())
        }
        _ => return,
    };
    let value = name.to_lowercase();
    const TEXT: &str = "This expression can be written more clearly with a boolean literal.";
    let Some(holder) = parent(node) else { return };
    if holder.kind() == "method_reference" {
        return;
    }
    if holder.kind() == "method_invocation" && holder.child_by_field_name("object") == Some(node) {
        let called = holder.child_by_field_name("name").map(|name| context.text(name));
        if matches!(called, Some("toString" | "booleanValue")) {
            let text = if called == Some("toString") {
                format!("\"{value}\"")
            } else {
                value
            };
            let fix = Fix::replace(holder.start_byte(), holder.end_byte(), text);
            context.report_fixed("BooleanLiteral", node, at, TEXT, &[fix]);
        }
        return;
    }
    if holder.kind() == "field_access" {
        return;
    }
    match target_type(context, node) {
        None | Some(Type::Variable(_)) => {}
        Some(Type::Class(class, _)) if class == BOOLEAN => {}
        Some(_) if bound_from_argument(context, node) => {}
        Some(_) => context.report_fixed(
            "BooleanLiteral",
            node,
            at,
            TEXT,
            &[Fix::replace(node.start_byte(), node.end_byte(), value)],
        ),
    }
}

/// javac infers the method type variable the argument fills from the argument alone (its lower bound): the
/// parameter is that bare variable, no other parameter names it, and nothing around the call gives it an exact type.
/// Only a target with a written type argument where the result type has the variable does that (`List<Object> l =
/// List.of(x)`); a statement, a result that is the bare variable, or a wildcard (`? extends`) does not.
fn bound_from_argument(context: &Context, node: Node) -> bool {
    let Some(list) = parent(node).filter(|list| list.kind() == "argument_list") else {
        return false;
    };
    let Some(call) = parent(list).filter(|call| call.kind() == "method_invocation") else {
        return false;
    };
    let Some(resolved) = context.resolver.resolve_call(call) else {
        return false;
    };
    let method = &resolved.method;
    let arguments: Vec<Node> = crate::engine::source::named_children(list)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect();
    let Some(position) = arguments.iter().position(|part| part.id() == node.id()) else {
        return false;
    };
    if call.child_by_field_name("type_arguments").is_some() {
        return false;
    }
    let last = method.generic_parameters.len().saturating_sub(1);
    if method.varargs && position >= last && arguments.len() > method.generic_parameters.len() {
        return false;
    }
    let formal = if method.varargs && position >= last {
        match method.generic_parameters.get(last) {
            Some(Type::Array(element))
                if arguments.len() != method.generic_parameters.len()
                    || !matches!(context.resolver.type_of(node), Some(Type::Array(_))) =>
            {
                Some(element.as_ref())
            }
            other => other,
        }
    } else {
        method.generic_parameters.get(position)
    };
    let position = position.min(last);
    let Some(Type::Variable(name)) = formal else {
        return false;
    };
    if !method.type_parameters.contains(name)
        || method
            .generic_parameters
            .iter()
            .enumerate()
            .any(|(at, kind)| at != position && mentions(kind, name))
    {
        return false;
    }
    let slot = match &method.generic_returns {
        Type::Variable(returned) if returned == name => return true,
        Type::Class(_, given) => given
            .iter()
            .position(|argument| matches!(argument, Type::Variable(own) if own == name)),
        _ => None,
    };
    if !mentions(&method.generic_returns, name) {
        return true;
    }
    if let Type::Array(element) = &method.generic_returns {
        let mut element = element.as_ref();
        while let Type::Array(inner) = element {
            element = inner.as_ref();
        }
        return matches!(element, Type::Variable(_));
    }
    let Some(slot) = slot else { return false };
    let Some(target) = written_target(context, call) else {
        return false;
    };
    let Some(target) = target else { return true };
    let target = target.trim();
    let Some(open) = target.find('<') else { return true };
    let inner = &target[open + 1..target.rfind('>').unwrap_or(target.len())];
    split_top(inner)
        .get(slot)
        .is_some_and(|argument| argument.trim().starts_with('?'))
}

/// The type written where the call's value goes, `None` inside when nothing takes the value.
fn written_target(context: &Context, call: Node) -> Option<Option<String>> {
    let mut at = call;
    let mut above = parent(at)?;
    while above.kind() == "parenthesized_expression" {
        at = above;
        above = parent(above)?;
    }
    match above.kind() {
        "expression_statement" => Some(None),
        "variable_declarator" if above.child_by_field_name("value") == Some(at) => {
            let declaration = parent(above)?;
            let written = declaration.child_by_field_name("type")?;
            (context.text(written) != "var").then(|| Some(context.text(written).to_string()))
        }
        "return_statement" => {
            let method = crate::engine::source::ancestor(above, &["method_declaration", "lambda_expression"])?;
            if method.kind() != "method_declaration" {
                return None;
            }
            Some(Some(context.text(method.child_by_field_name("type")?).to_string()))
        }
        "argument_list" => {
            let outer = parent(above)?;
            let resolved = match outer.kind() {
                "method_invocation" => context.resolver.resolve_call(outer)?,
                "object_creation_expression" => match context.resolver.resolve_constructor(outer) {
                    Some(resolved) => resolved,
                    None if crate::java::javac::classes::diamond(context.file, outer) => return Some(None),
                    None => return None,
                },
                _ => return None,
            };
            let given: Vec<Node> = crate::engine::source::named_children(above)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .collect();
            let place = given.iter().position(|part| part.id() == at.id())?;
            let shown = split_top(&resolved.method.shown);
            let written = shown.get(place.min(shown.len().saturating_sub(1)))?.trim();
            Some(Some(written.strip_suffix("...").unwrap_or(written).to_string()))
        }
        _ => None,
    }
}

fn split_top(text: &str) -> Vec<&str> {
    let (mut depth, mut start, mut parts) = (0, 0, Vec::new());
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'<' => depth += 1,
            b'>' => depth -= 1,
            b',' if depth == 0 => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}
