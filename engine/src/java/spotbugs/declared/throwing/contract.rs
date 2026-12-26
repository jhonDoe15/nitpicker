//! Methods whose `throws Exception` or `throws Throwable` a contract fixes, so it is not the author's to narrow. SpotBugs
//! reports them when it cannot see the contract; nitpicker reads it from the source.
//! - `@Override`: javac rejects a checked exception the overridden method does not cover, so a supertype declares it,
//!   whether or not that supertype is on the class path.
//! - Spring Retry's `@Recover`: it stands in for the retried method and takes its signature.
//! - An AspectJ `@Around` advice that calls `proceed()`, which declares `Throwable`.
use crate::engine::source::named_children;
use crate::java::spotbugs::Context;
use crate::java::spotbugs::idioms::Compiled;
use tree_sitter::Node;

const OVERRIDE: &[&str] = &["Override", "java.lang.Override"];
const RECOVER: &str = "org.springframework.retry.annotation.Recover";
const AROUND: &str = "org.aspectj.lang.annotation.Around";
const JOIN_POINT: &str = "ProceedingJoinPoint";

pub fn fixed(context: &Context, method: &Compiled) -> bool {
    let declaration = method.member;
    let annotations = context.resolver.annotation_names(declaration);
    let has = |wanted: &str| annotations.iter().any(|name| name == wanted);
    OVERRIDE.iter().any(|name| has(name)) || has(RECOVER) || has(AROUND) && proceeds(context, method)
}

fn join_points<'f>(context: &'f Context, declaration: Node) -> Vec<&'f str> {
    let Some(parameters) = declaration.child_by_field_name("parameters") else {
        return Vec::new();
    };
    named_children(parameters)
        .into_iter()
        .filter(|parameter| {
            parameter
                .child_by_field_name("type")
                .is_some_and(|kind| context.text(kind).rsplit('.').next() == Some(JOIN_POINT))
        })
        .filter_map(|parameter| parameter.child_by_field_name("name"))
        .map(|name| context.text(name))
        .collect()
}

fn proceeds(context: &Context, method: &Compiled) -> bool {
    let join_points = join_points(context, method.member);
    method.nodes.iter().any(|node| {
        node.kind() == "method_invocation"
            && node
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == "proceed")
            && node
                .child_by_field_name("object")
                .is_some_and(|object| join_points.contains(&context.text(object)))
    })
}
