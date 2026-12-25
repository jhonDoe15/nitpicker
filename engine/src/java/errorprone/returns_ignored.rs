//! ReturnValueIgnored: the result of a call to one of a fixed set of side-effect-free methods is dropped.
use super::Context;
use super::ignored_fix::report_dropped;
use super::ignored_matchers::expected;
use super::returns::referenced;
use super::unused::{dropped, exception_testing, function_returns_void, mocking, throwing_type};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, parent};
use crate::java::types::expr::Receiver;
use crate::java::types::model::{ClassInfo, Method, Type};
use tree_sitter::Node;

const NAME: &str = "ReturnValueIgnored";
const VOID: Type = Type::Primitive("void");
const THROW_ASSERTIONS: [&str; 12] = [
    "assertThrows",
    "assertThrowsExactly",
    "assertThatThrownBy",
    "assertThatCode",
    "isThrownBy",
    "catchThrowable",
    "catchThrowableOfType",
    "catchException",
    "catchRuntimeException",
    "catchIllegalArgumentException",
    "catchIllegalStateException",
    "expectThrows",
];

fn call_named<'t>(context: &Context, node: Option<Node<'t>>, wanted: &str) -> Option<Node<'t>> {
    let node = node.filter(|node| node.kind() == "method_invocation")?;
    node.child_by_field_name("name")
        .filter(|name| context.text(*name) == wanted)
        .map(|_| node)
}

/// The assertion chain says that nothing is thrown: it starts at `assertThatNoException()` or goes on to
/// `doesNotThrowAnyException()`.
fn expects_no_exception(context: &Context, call: Node) -> bool {
    let named = |at: Node, wanted: &str| {
        at.child_by_field_name("name")
            .is_some_and(|name| context.text(name) == wanted)
    };
    let below = std::iter::successors(Some(call), |at| {
        at.child_by_field_name("object")
            .filter(|object| object.kind() == "method_invocation")
    });
    let above = std::iter::successors(Some(call), |at| {
        parent(*at).filter(|up| {
            up.kind() == "method_invocation"
                && up
                    .child_by_field_name("object")
                    .is_some_and(|object| object.id() == at.id())
        })
    });
    below.into_iter().any(|at| named(at, "assertThatNoException"))
        || above.into_iter().any(|at| named(at, "doesNotThrowAnyException"))
}

/// The call resolves to a test library, or does not resolve at all: a project method of the same name is no assertion.
fn test_library(context: &Context, call: Node) -> bool {
    const LIBRARIES: [&str; 5] = [
        "org.junit.",
        "junit.",
        "org.assertj.",
        "org.testng.",
        "com.googlecode.catchexception.",
    ];
    context
        .resolver
        .call_formals(call)
        .is_none_or(|(resolved, _)| LIBRARIES.iter().any(|library| resolved.declaring.starts_with(library)))
}

/// Any call or method reference lexically inside a lambda or anonymous class passed to an exception-expecting
/// assertion (`assertThrows`, `assertThatThrownBy`, `assertThatCode`, etc., or a throwing callback type other than
/// `assertDoesNotThrow` / `assertThatCode(...).doesNotThrowAnyException()`), including calls inside nested lambdas or
/// followed by cleanup/`return null`.
fn inside_throw_assertion(context: &Context, node: Node) -> bool {
    let mut at = Some(node);
    while let Some(current) = at {
        if matches!(
            current.kind(),
            "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration"
        ) {
            break;
        }
        let expr = match current.kind() {
            "lambda_expression" | "method_reference" => Some(current),
            "class_body" => parent(current).filter(|up| up.kind() == "object_creation_expression"),
            _ => None,
        };
        if let Some(mut arg) = expr {
            let target_node = arg;
            while let Some(up) =
                parent(arg).filter(|up| matches!(up.kind(), "parenthesized_expression" | "cast_expression"))
            {
                arg = up;
            }
            let call = parent(arg)
                .filter(|up| up.kind() == "argument_list")
                .and_then(parent)
                .filter(|up| up.kind() == "method_invocation");
            let call_name = call
                .and_then(|call| call.child_by_field_name("name"))
                .map(|name| context.text(name));
            let does_not_throw =
                call_name == Some("assertDoesNotThrow") || call.is_some_and(|call| expects_no_exception(context, call));
            if !does_not_throw {
                if call.is_some_and(|call| {
                    call_name.is_some_and(|name| THROW_ASSERTIONS.contains(&name)) && test_library(context, call)
                }) {
                    return true;
                }
                if context
                    .resolver
                    .type_of(target_node)
                    .is_some_and(|kind| throwing_type(context, &kind.name()))
                {
                    return true;
                }
            }
        }
        at = parent(current);
    }
    false
}

/// `then(mock).should().m(...)`: BDDMockito's form of `verify(mock).m(...)`, which records a call, not a value.
fn bdd_verification(context: &Context, node: Node) -> bool {
    let should = call_named(context, node.child_by_field_name("object"), "should");
    let Some(then) = call_named(
        context,
        should.and_then(|should| should.child_by_field_name("object")),
        "then",
    ) else {
        return false;
    };
    context
        .resolver
        .call_formals(then)
        .is_some_and(|(resolved, _)| resolved.method.is_static && resolved.declaring == "org.mockito.BDDMockito")
}

/// The one expression statement of a `try` block that has a `catch`, next to only `return`, `break`, `continue` or
/// `throw`: the call runs for what it throws, as in
/// `try { type.getDeclaredConstructor(); return true; } catch (NoSuchMethodException e) { return false; }`. Calls on a
/// `String`, a stream or an `Optional` are not probes.
fn probe(node: Node, declaring: &str) -> bool {
    let Some(own) = parent(node).filter(|statement| statement.kind() == "expression_statement") else {
        return false;
    };
    let Some(block) = parent(own) else { return false };
    let Some(statement) = parent(block).filter(|statement| statement.kind() == "try_statement") else {
        return false;
    };
    let plain = |part: &Node| {
        part.id() == own.id()
            || matches!(
                part.kind(),
                "return_statement" | "break_statement" | "continue_statement" | "throw_statement"
            )
    };
    let quiet = declaring == "java.lang.String"
        || declaring == "java.util.Optional"
        || declaring.starts_with("java.util.stream.");
    !quiet
        && statement
            .child_by_field_name("body")
            .is_some_and(|body| body.id() == block.id())
        && children(statement).iter().any(|part| part.kind() == "catch_clause")
        && crate::engine::source::named_children(block)
            .iter()
            .filter(|part| !part.kind().ends_with("comment"))
            .all(plain)
}

/// `owner.getItems().size();`: the statement loads a lazy collection that a getter of another object returns.
fn lazy_load(context: &Context, node: Node, name: &str) -> bool {
    let getter = |call: Node| {
        let named = call
            .child_by_field_name("name")
            .map(|name| context.text(name))
            .unwrap_or_default();
        let empty = call
            .child_by_field_name("arguments")
            .is_some_and(|list| list.named_child_count() == 0);
        let other = call
            .child_by_field_name("object")
            .is_some_and(|owner| owner.kind() != "this");
        let index = context.resolver.index;
        let collection = context.resolver.resolve_call(call).is_some_and(|resolved| {
            let returned = resolved.method.returns.name();
            index.is_subtype(&returned, "java.util.Collection") || index.is_subtype(&returned, "java.util.Map")
        });
        named.len() > 3 && named.starts_with("get") && empty && other && collection
    };
    name == "size"
        && node
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() == "method_invocation" && getter(object))
}

fn message(name: &str) -> String {
    format!("Return value of '{name}' must be used")
}

fn call(context: &Context, node: Node) {
    let Some(place) = dropped(node) else { return };
    if place.id() != node.id() && function_returns_void(context, place) != Some(true) {
        return;
    }
    let Some(name) = node.child_by_field_name("name").map(|name| context.text(name)) else {
        return;
    };
    let Some(resolved) = context.resolver.resolve_call(node) else {
        return;
    };
    let method = &resolved.method;
    if method.returns == VOID
        || method.returns.name() == "java.lang.Void"
        || context
            .resolver
            .type_of(node)
            .is_some_and(|kind| kind.name() == "java.lang.Void")
    {
        return;
    }
    let index = context.resolver.index;
    let Some(declaring) = index.get(&resolved.declaring) else {
        return;
    };
    let receiver = if node.child_by_field_name("object").is_some() {
        resolved.receiver.name()
    } else {
        resolved.declaring.clone()
    };
    if !expected(
        index,
        &receiver,
        &declaring.package,
        method,
        &context.resolver.scope.package,
    ) {
        return;
    }
    if mocking(context, node)
        || exception_testing(context, node)
        || inside_throw_assertion(context, node)
        || bdd_verification(context, node)
    {
        return;
    }
    if place.id() == node.id() && (probe(node, &resolved.declaring) || lazy_load(context, node, name)) {
        return;
    }
    let Some(at) = node.child_by_field_name("arguments").map(|list| list.start_byte()) else {
        return;
    };
    report_dropped(context, NAME, node, at, &message(name), Vec::new());
}

fn new_class(context: &Context, node: Node) {
    let Some(place) = dropped(node) else { return };
    if place.id() != node.id() && function_returns_void(context, place) != Some(true) {
        return;
    }
    let Some(created) = node.child_by_field_name("type") else {
        return;
    };
    let Some(kind) = context
        .resolver
        .type_node(created)
        .filter(|kind| matches!(kind, Type::Class(..)))
    else {
        return;
    };
    if !context
        .resolver
        .index
        .is_subtype(&kind.name(), "com.google.inject.Module")
        || mocking(context, node)
        || exception_testing(context, node)
        || inside_throw_assertion(context, node)
    {
        return;
    }
    let start = children(node)
        .into_iter()
        .find(|part| part.kind() == "new")
        .map_or(node.start_byte(), |word| word.start_byte());
    context.report_fixed(
        NAME,
        node,
        start,
        &format!("Ignored return value of '{}'", context.text(created)),
        &[],
    );
}

pub fn qualifier_owner(context: &Context, qualifier: Node) -> Option<String> {
    match context.resolver.receiver(qualifier) {
        Some(Receiver::Value(kind)) => Some(kind.name()),
        Some(Receiver::Static(name)) => Some(name),
        None => context.resolver.type_node(qualifier).map(|kind| kind.erased().name()),
    }
}

fn reference(context: &Context, node: Node) {
    let parts = children(node);
    let (Some(qualifier), Some(last)) = (parts.first().copied(), parts.last().copied()) else {
        return;
    };
    let constructor = last.kind() == "new";
    let index = context.resolver.index;
    let Some(target) = context.resolver.type_of(node) else {
        return;
    };
    let Some((_, function)) = index.functional_method(&target.name()) else {
        return;
    };
    if function.returns != VOID
        || throwing_type(context, &target.name())
        || mocking(context, node)
        || inside_throw_assertion(context, node)
    {
        return;
    }
    let name = if constructor { "<init>" } else { context.text(last) };
    let Some(receiver) = qualifier_owner(context, qualifier) else {
        return;
    };
    let candidates = referenced(context, qualifier, name, function.parameters.len());
    let verdict = |(class, method): &(&ClassInfo, &Method)| {
        let nothing = !constructor && (method.returns == VOID || method.returns.name() == "java.lang.Void");
        !nothing
            && expected(
                index,
                &receiver,
                &class.package,
                method,
                &context.resolver.scope.package,
            )
    };
    if !candidates.is_empty() && candidates.iter().all(verdict) {
        let shown = if constructor { context.text(qualifier) } else { name };
        context.report_fixed(NAME, node, node.start_byte(), &message(shown), &[]);
    }
}

pub fn return_value_ignored(context: &Context, node: Node) {
    match node.tag() {
        "method_invocation" => call(context, node),
        "object_creation_expression" => new_class(context, node),
        "method_reference" => reference(context, node),
        _ => {}
    }
}
