//! Checks on single expressions and statements that ask what a name or a call stands for.
use super::Context;
use super::fixes::Fix;
use super::vars::{Named, named};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::expr::Receiver;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub fn assert_false(context: &Context, node: Node) {
    if node.tag() != "assert_statement" {
        return;
    }
    let condition = children(node)
        .into_iter()
        .find(|part| part.is_named() && !part.kind().ends_with("comment"));
    if condition.is_some_and(|condition| condition.kind() == "false") {
        let message = "Assertions may be disabled at runtime and do not guarantee that execution will halt here; consider throwing an exception instead";
        let fix = Fix::replace(node.start_byte(), node.end_byte(), "throw new AssertionError()");
        context.report_fixed("AssertFalse", node, node.start_byte(), message, &[fix]);
    }
}

fn enum_type(context: &Context, kind: &Type) -> bool {
    matches!(kind, Type::Class(name, _) if context.resolver.index.is_subtype(name, "java.lang.Enum"))
}

const ORDINAL: &str = "You should almost never invoke the Enum.ordinal() method or depend on the enum values by index.";

pub fn enum_ordinal(context: &Context, node: Node) {
    match node.tag() {
        "method_invocation" => {
            let name = node
                .child_by_field_name("name")
                .map(|name| context.text(name))
                .unwrap_or_default();
            if name != "ordinal"
                || node
                    .child_by_field_name("arguments")
                    .is_some_and(|list| list.named_child_count() > 0)
            {
                return;
            }
            let Some(call) = context.resolver.resolve_call(node) else {
                return;
            };
            if !call.method.is_static && enum_type(context, &call.receiver) {
                let at = node
                    .child_by_field_name("arguments")
                    .map_or(node.start_byte(), |list| list.start_byte());
                context.report("EnumOrdinal", node, at, ORDINAL);
            }
        }
        "array_access" => {
            let Some(array) = node
                .child_by_field_name("array")
                .filter(|array| array.kind() == "method_invocation")
            else {
                return;
            };
            if array.child_by_field_name("name").map(|name| context.text(name)) != Some("values") {
                return;
            }
            let Some(call) = context.resolver.resolve_call(array) else {
                return;
            };
            if !call.method.is_static || !context.resolver.index.is_subtype(&call.declaring, "java.lang.Enum") {
                return;
            }
            let around = crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, node)
                .unwrap_or_default();
            let inside = call.declaring == around
                || call
                    .declaring
                    .strip_prefix(around.as_str())
                    .is_some_and(|rest| rest.starts_with(['.', '$']));
            if !inside {
                let at = children(node)
                    .into_iter()
                    .find(|part| part.kind() == "[")
                    .map_or(node.start_byte(), |open| open.start_byte());
                context.report("EnumOrdinal", node, at, ORDINAL);
            }
        }
        _ => {}
    }
}

/// An identifier that is read as a value, not the name of something being declared or called.
pub fn value_name(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    if ["name", "field", "parameters"]
        .iter()
        .any(|field| holder.child_by_field_name(field) == Some(node))
    {
        return false;
    }
    !matches!(
        holder.kind(),
        "inferred_parameters"
            | "labeled_statement"
            | "break_statement"
            | "continue_statement"
            | "scoped_identifier"
            | "annotation"
            | "marker_annotation"
            | "element_value_pair"
            | "method_reference"
            | "package_declaration"
            | "import_declaration"
            | "scoped_type_identifier"
    )
}

pub fn void_used(context: &Context, node: Node) {
    let at = match node.tag() {
        "identifier" => {
            if !value_name(node) || !context.resolver.is_variable(node, context.text(node)) {
                return;
            }
            node.start_byte()
        }
        "field_access" => {
            let Some(object) = node.child_by_field_name("object") else {
                return;
            };
            if !matches!(
                context.resolver.receiver(object),
                Some(Receiver::Value(_) | Receiver::Static(_))
            ) {
                return;
            }
            children(node)
                .into_iter()
                .find(|part| part.kind() == ".")
                .map_or(node.start_byte(), |dot| dot.start_byte())
        }
        _ => return,
    };
    let assigned = parent(node).is_some_and(|holder| {
        holder.kind() == "assignment_expression" && holder.child_by_field_name("left") == Some(node)
    });
    if assigned || !matches!(context.resolver.type_of(node), Some(Type::Class(name, _)) if name == "java.lang.Void") {
        return;
    }
    let message = "Using a Void-typed variable is potentially confusing, and can be replaced with a literal `null`.";
    context.report_fixed(
        "VoidUsed",
        node,
        at,
        message,
        &[Fix::replace(node.start_byte(), node.end_byte(), "null")],
    );
}

pub fn object_equals_for_primitives(context: &Context, node: Node) {
    if node.tag() != "method_invocation" {
        return;
    }
    let name = node
        .child_by_field_name("name")
        .map(|name| context.text(name))
        .unwrap_or_default();
    let known = match name {
        "equals" => context.resolver.matches_sig(node, "java.util.Objects#equals(_,_)"),
        "equal" => context
            .resolver
            .matches_sig(node, "com.google.common.base.Objects#equal(_,_)"),
        _ => false,
    };
    if !known {
        return;
    }
    let arguments = node
        .child_by_field_name("arguments")
        .map(crate::engine::source::named_children)
        .unwrap_or_default();
    let kinds: Vec<Option<Type>> = arguments
        .iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .map(|part| context.resolver.type_of(*part))
        .collect();
    let whole = |kind: &Option<Type>| matches!(kind, Some(Type::Primitive(name)) if !matches!(*name, "double" | "float" | "void"));
    if kinds.len() == 2 && kinds.iter().all(whole) {
        let at = node
            .child_by_field_name("arguments")
            .map_or(node.start_byte(), |list| list.start_byte());
        let text = format!("({} == {})", context.text(arguments[0]), context.text(arguments[1]));
        let fix = Fix::replace(node.start_byte(), node.end_byte(), text);
        context.report_fixed(
            "ObjectEqualsForPrimitives",
            node,
            at,
            "Avoid unnecessary boxing by using plain == for primitive types.",
            &[fix],
        );
    }
}

fn only_string_literals(context: &Context, node: Node) -> bool {
    match node.kind() {
        "string_literal" => true,
        "binary_expression" => {
            node.child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "+")
                && ["left", "right"].iter().all(|side| {
                    node.child_by_field_name(side)
                        .is_some_and(|part| only_string_literals(context, part))
                })
        }
        _ => false,
    }
}

fn inside_parentheses(mut node: Node) -> Node {
    while node.kind() == "parenthesized_expression" {
        let Some(inner) = crate::engine::source::named_children(node)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"))
        else {
            break;
        };
        node = inner;
    }
    node
}

const PARENTHESES: &str =
    "These parentheses are unnecessary; it is unlikely the code will be misinterpreted without them";

pub fn unnecessary_parentheses(context: &Context, node: Node) {
    if node.tag() == "annotation" {
        if context.text(node).ends_with("()") {
            let name = node
                .child_by_field_name("name")
                .map(|name| context.text(name))
                .unwrap_or_default();
            let fix = Fix::replace(node.start_byte(), node.end_byte(), format!("@{name}"));
            context.report_fixed("UnnecessaryParentheses", node, node.start_byte(), PARENTHESES, &[fix]);
        }
        return;
    }
    if node.tag() != "parenthesized_expression" {
        return;
    }
    let Some(holder) = parent(node) else { return };
    if matches!(
        holder.kind(),
        "if_statement"
            | "while_statement"
            | "do_statement"
            | "for_statement"
            | "switch_expression"
            | "switch_statement"
            | "synchronized_statement"
    ) {
        return;
    }
    let Some(inner) = crate::engine::source::named_children(node)
        .into_iter()
        .find(|part| !part.kind().ends_with("comment"))
    else {
        return;
    };
    let needed = match inner.kind() {
        "identifier"
        | "this"
        | "field_access"
        | "method_invocation"
        | "array_access"
        | "parenthesized_expression"
        | "object_creation_expression"
        | "method_reference"
        | "class_literal" => false,
        "lambda_expression" => {
            holder.kind() == "lambda_expression"
                && holder
                    .child_by_field_name("body")
                    .is_some_and(|body| inside_parentheses(body) == inner)
        }
        "string_literal" => false,
        kind if kind.ends_with("_literal") || matches!(kind, "true" | "false" | "null_literal") => false,
        "unary_expression" | "update_expression" => {
            let sign = inner
                .child(0)
                .is_some_and(|operator| matches!(operator.kind(), "+" | "-"))
                && inner.kind() == "unary_expression";
            if holder.kind() == "cast_expression" && sign {
                let primitive = holder.child_by_field_name("type").is_some_and(|kind| {
                    matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type")
                });
                if !primitive {
                    return;
                }
            }
            matches!(holder.kind(), "field_access" | "method_invocation")
                && holder.child_by_field_name("object") == Some(node)
        }
        "binary_expression" => true,
        _ => true,
    };
    let _ = only_string_literals;
    if !needed {
        let fix = Fix::replace(node.start_byte(), inner.start_byte(), " ").and(inner.end_byte(), node.end_byte(), "");
        context.report_fixed("UnnecessaryParentheses", node, node.start_byte(), PARENTHESES, &[fix]);
    }
}

const UNUSED_EXCEPTION: &str = "This catch block catches an exception and re-throws another, but swallows the caught exception rather than setting it as a cause. This can make debugging harder.";

pub fn unused_exception(context: &Context, node: Node) {
    if node.tag() != "catch_clause" {
        return;
    }
    let Some(parameter) = children(node)
        .into_iter()
        .find(|part| part.kind() == "catch_formal_parameter")
    else {
        return;
    };
    let Some(name) = parameter.child_by_field_name("name").map(|name| context.text(name)) else {
        return;
    };
    if name.starts_with("unused") || name == "_" {
        return;
    }
    let kinds: Vec<Node> = children(parameter)
        .into_iter()
        .filter(|part| part.kind() == "catch_type")
        .flat_map(crate::engine::source::named_children)
        .collect();
    if let [kind] = kinds.as_slice() {
        let exact = context
            .resolver
            .type_node(*kind)
            .map(|kind| kind.name())
            .unwrap_or_default();
        if matches!(
            exact.as_str(),
            "java.lang.InterruptedException" | "java.io.InterruptedIOException"
        ) {
            return;
        }
    }
    let Some(body) = node.child_by_field_name("body") else {
        return;
    };
    let mut used = false;
    crate::engine::source::walk(body, |part| {
        used |= part.kind() == "identifier" && context.text(part) == name && value_name(part)
    });
    if used || !throws_outside_try(body) {
        return;
    }
    context.report_fixed(
        "UnusedException",
        parameter,
        node.start_byte(),
        UNUSED_EXCEPTION,
        &super::unused_fix::fixes(context, node, parameter, name),
    );
}

fn throws_outside_try(node: Node) -> bool {
    children(node).into_iter().any(|part| match part.kind() {
        "throw_statement" => true,
        "try_statement" | "try_with_resources_statement" => false,
        _ => throws_outside_try(part),
    })
}

pub fn string_splitter(context: &Context, node: Node) {
    if node.tag() != "method_invocation"
        || node.child_by_field_name("name").map(|name| context.text(name)) != Some("split")
    {
        return;
    }
    let known = context
        .resolver
        .matches_sig(node, "java.lang.String#split(java.lang.String)")
        || context
            .resolver
            .matches_sig(node, "java.util.regex.Pattern#split(java.lang.CharSequence)");
    let Some(holder) = parent(node).filter(|_| known) else {
        return;
    };
    let direct = match holder.kind() {
        "enhanced_for_statement" => holder.child_by_field_name("value") == Some(node),
        "array_access" => holder.child_by_field_name("array") == Some(node),
        "variable_declarator" => holder.child_by_field_name("value") == Some(node) && split_variable(context, holder),
        _ => false,
    };
    if direct {
        let at = node
            .child_by_field_name("arguments")
            .map_or(node.start_byte(), |list| list.start_byte());
        context.report_fixed(
            "StringSplitter",
            node,
            at,
            "String.split(String) has surprising behavior",
            &[super::splitter_fix::fix(context, node)],
        );
    }
}

/// A local variable that holds the pieces and is only looped over, indexed or asked for its length.
fn split_variable(context: &Context, declarator: Node) -> bool {
    let Some(name) = declarator.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    if parent(declarator).is_none_or(|holder| holder.kind() != "local_variable_declaration") {
        return false;
    }
    let around = crate::engine::source::ancestor(
        declarator,
        &[
            "method_declaration",
            "constructor_declaration",
            "compact_constructor_declaration",
            "lambda_expression",
            "class_body",
            "interface_body",
            "enum_body_declarations",
        ],
    );
    let Some(around) = around.filter(|around| !around.kind().contains("body")) else {
        return false;
    };
    let mut fine = true;
    crate::engine::source::walk(around, |part| {
        if part.kind() != "identifier" || context.text(part) != name || !value_name(part) {
            return;
        }
        // Only the uses of this local count: a field of the same name, read before the local or through `this`, is
        // another variable.
        if !matches!(named(context, part), Some(Named::Variable(found)) if found.id() == declarator.id()) {
            return;
        }
        let Some(mut holder) = parent(part) else { return };
        if holder.kind() == "argument_list" {
            let Some(call) = parent(holder) else { return };
            holder = call;
        }
        fine &= fixed_use(context, holder, name) == Some(true);
    });
    fine
}

/// Error Prone's scan for a fix of one use of the pieces, from the tree around the use: javac's tree scanner keeps
/// the answer of the last child it scans, so `copyOfRange(parts, i, parts.length)` counts as fixed by its last argument.
fn fixed_use(context: &Context, node: Node, name: &str) -> Option<bool> {
    let named = |part: Option<Node>| part.is_some_and(|part| part.kind() == "identifier" && context.text(part) == name);
    match node.kind() {
        "enhanced_for_statement" => Some(named(node.child_by_field_name("value"))),
        "array_access" => Some(named(node.child_by_field_name("array"))),
        "field_access" => Some(
            named(node.child_by_field_name("object"))
                && node
                    .child_by_field_name("field")
                    .is_some_and(|field| context.text(field) == "length"),
        ),
        "method_invocation" => {
            let selected = node.child_by_field_name("object").map(|_| false);
            let arguments = node
                .child_by_field_name("arguments")
                .map(named_children)
                .unwrap_or_default();
            let arguments: Vec<Node> = arguments
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .collect();
            match arguments.last() {
                Some(last) => fixed_use(context, *last, name),
                None => selected,
            }
        }
        _ => {
            let parts: Vec<Node> = named_children(node)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .collect();
            parts.last().and_then(|last| fixed_use(context, *last, name))
        }
    }
}
