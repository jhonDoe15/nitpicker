//! Whether a node sits in code that tests run, the way `ASTHelpers.isJUnitTestCode` and `isTestNgTestCode` decide.
use super::Context;
use super::hierarchy::{declared_method, super_methods};
use crate::engine::source::parent;
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

fn annotated_with(context: &Context, declaration: Node, prefix: &str) -> bool {
    context
        .resolver
        .annotation_names(declaration)
        .iter()
        .any(|name| name.starts_with(prefix))
}

fn method_annotated(context: &Context, method: Node, prefix: &str) -> bool {
    if annotated_with(context, method, prefix) {
        return true;
    }
    let Some((origin, declared)) = declared_method(context, method) else {
        return false;
    };
    super_methods(context.resolver.index, origin, declared)
        .iter()
        .any(|(_, above)| above.detail.annotations.iter().any(|name| name.starts_with(prefix)))
}

fn class_name<'f>(context: &'f Context, class: Node) -> Option<&'f String> {
    context.resolver.scope.names.get(&class.id())
}

fn walk_up(context: &Context, node: Node, junit: bool) -> bool {
    let is_test = |at: Node| match at.kind() {
        "method_declaration" => method_annotated(context, at, if junit { "org.junit." } else { "org.testng." }),
        kind if !TYPE_DECLARATIONS.contains(&kind) => false,
        _ if junit => is_junit_class(context, at),
        _ => annotated_with(context, at, "org.testng."),
    };
    std::iter::successors(Some(node), |at| parent(*at)).any(is_test)
}

/// A JUnit 3 `TestCase`, or a class that names its JUnit 4 runner.
fn is_junit_class(context: &Context, class: Node) -> bool {
    let index = context.resolver.index;
    let is_case = class_name(context, class).is_some_and(|name| index.is_subtype(name, "junit.framework.TestCase"));
    let mut annotations = context.resolver.annotation_names(class).into_iter();
    is_case || annotations.any(|name| name == "org.junit.runner.RunWith")
}

pub fn is_junit_test_code(context: &Context, node: Node) -> bool {
    walk_up(context, node, true)
}

pub fn is_testng_test_code(context: &Context, node: Node) -> bool {
    walk_up(context, node, false)
}
