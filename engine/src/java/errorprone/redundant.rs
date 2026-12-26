//! RedundantOverride: an override whose body only calls the method it overrides through `super` with its own
//! parameters, with nothing else changed (modifiers, annotations, doc comment, comments in the body).
use super::Context;
use super::fixes::Fix;
use super::hierarchy::{declared_method, formals, super_methods};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, named_children};
use crate::java::errorprone::annotated::documented;
use crate::java::types::model::{Method, target};
use tree_sitter::Node;

/// Modifier bits javac's `getModifiers` gives: public, private, protected, static, final, synchronized, native, abstract, strictfp.
const MODIFIERS: u16 = 0x0d3f;

pub fn redundant_override(context: &Context, node: Node) {
    if node.tag() != "method_declaration" {
        return;
    }
    let Some(body) = node.child_by_field_name("body") else {
        return;
    };
    let mut statements = named_children(body);
    statements.retain(|part| !part.kind().ends_with("comment"));
    let [statement] = statements[..] else { return };
    let Some(call) = single_call(statement).filter(|call| {
        let receiver = call.child_by_field_name("object");
        receiver.is_some_and(|receiver| receiver.kind() == "super")
    }) else {
        return;
    };
    let Some((origin, declared)) = declared_method(context, node) else {
        return;
    };
    let above = super_methods(context.resolver.index, origin, declared);
    let Some((declaring, overridden)) = above.into_iter().find(|(declaring, _)| !declaring.is_interface) else {
        return;
    };
    let is_other_package = declaring.package != origin.package;
    if !passes_on(context, node, call, overridden)
        || documented(context, node)
        || declared.detail.access & MODIFIERS != overridden.detail.access & MODIFIERS
        || declared.detail.access & 4 != 0 && is_other_package
        || !same_annotations(context, declared, overridden)
        || body_has_comment(body)
    {
        return;
    }
    let at = node.child_by_field_name("name").unwrap_or(node).start_byte();
    let fix = Fix::replace(node.start_byte(), node.end_byte(), "");
    let message = "This overriding method is redundant, and can be removed.";
    context.report_fixed("RedundantOverride", node, at, message, &[fix]);
}

/// Whether the call is one of the overridden method with the method's own parameters, in their order.
fn passes_on(context: &Context, method: Node, call: Node, overridden: &Method) -> bool {
    let parameters = formals(method);
    let mut arguments = call.child_by_field_name("arguments").map_or_default(named_children);
    arguments.retain(|part| !part.kind().ends_with("comment"));
    let name = call.child_by_field_name("name").map(|name| context.text(name));
    name == Some(overridden.name.as_str())
        && arguments.len() == overridden.parameters.len()
        && arguments.len() == parameters.len()
        && parameters.iter().zip(&arguments).all(|(parameter, argument)| {
            argument.kind() == "identifier" && parameter_name(context, *parameter) == Some(context.text(*argument))
        })
}

/// Whether the methods and their parameters carry the same annotations, but for `@Override`.
fn same_annotations(context: &Context, declared: &Method, overridden: &Method) -> bool {
    let differ = |own: &[String], theirs: &[String], element: &str| {
        let own = declaration_annotations(context, own, element);
        let theirs = declaration_annotations(context, theirs, element);
        let only_own = own.iter().filter(|name| !theirs.contains(name));
        let only_theirs = theirs.iter().filter(|name| !own.contains(name));
        only_own.chain(only_theirs).cloned().collect::<Vec<_>>()
    };
    let (own, theirs) = (&declared.detail, &overridden.detail);
    let of_parameter = |lists: &[Vec<String>], at: usize| lists.get(at).cloned().unwrap_or_default();
    let on_method = differ(&own.annotations, &theirs.annotations, "METHOD");
    on_method.iter().all(|name| name == "java.lang.Override")
        && (0..declared.parameters.len()).all(|at| {
            let own = of_parameter(&own.parameter_annotations, at);
            let theirs = of_parameter(&theirs.parameter_annotations, at);
            differ(&own, &theirs, "PARAMETER").is_empty()
        })
}

/// `return call(...);` or `call(...);`, where the call is the whole expression.
fn single_call(statement: Node) -> Option<Node> {
    let expression = match statement.kind() {
        "return_statement" | "expression_statement" => named_children(statement)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"))?,
        _ => return None,
    };
    (expression.kind() == "method_invocation").then_some(expression)
}

fn parameter_name<'f>(context: &'f Context, parameter: Node) -> Option<&'f str> {
    let name = match parameter.kind() {
        "spread_parameter" => children(parameter)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")?
            .child_by_field_name("name")?,
        _ => parameter.child_by_field_name("name")?,
    };
    Some(context.text(name))
}

/// The annotations javac keeps on the symbol: an annotation type that may only be used on types is left out.
fn declaration_annotations(context: &Context, names: &[String], element: &str) -> Vec<String> {
    let index = context.resolver.index;
    let mut out: Vec<String> = Vec::new();
    for name in names {
        let typed_only = index
            .get(name)
            .and_then(|info| info.targets)
            .is_some_and(|bits| bits & target::bit("TYPE_USE") != 0 && bits & target::bit(element) == 0);
        if !typed_only && !out.contains(name) {
            out.push(name.clone());
        }
    }
    out
}

fn body_has_comment(body: Node) -> bool {
    let mut found = false;
    crate::engine::source::walk(body, |part| {
        found |= matches!(part.kind(), "block_comment" | "line_comment");
    });
    found
}
