//! ClassNewInstance: `Class.newInstance()` bypasses exception checking; prefer `getDeclaredConstructor().newInstance()`.
use super::Context;
use super::fixes::Fix;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::types::model::Type;
use tree_sitter::Node;

const MESSAGE: &str = "Class.newInstance() bypasses exception checking; prefer getDeclaredConstructor().newInstance()";
const REFLECTIVE: &str = "java.lang.ReflectiveOperationException";
const THROWN: [&str; 4] = [
    "java.lang.InstantiationException",
    "java.lang.IllegalAccessException",
    "java.lang.reflect.InvocationTargetException",
    "java.lang.NoSuchMethodException",
];

fn is_new_instance(context: &Context, call: Node) -> bool {
    call.kind() == "method_invocation"
        && call
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "newInstance")
        && call.child_by_field_name("object").is_some()
        && context.resolver.matches_sig(call, "java.lang.Class#newInstance(_*)")
}

fn subtype(context: &Context, kind: &str, of: &str) -> bool {
    context.resolver.index.is_subtype(kind, of)
}

fn class_name(kind: Option<Type>) -> Option<String> {
    match kind? {
        Type::Class(name, _) => Some(name),
        _ => None,
    }
}

/// What is left of the four exceptions after the handlers: the types that no handler covers.
fn unhandled<'n>(context: &Context, handled: impl Iterator<Item = &'n String>) -> Vec<&'static str> {
    let mut left: Vec<&'static str> = THROWN.to_vec();
    for precise in handled {
        left.retain(|element| !subtype(context, element, precise));
    }
    left
}

fn fix_exceptions(context: &Context, call: Node, fix: &mut Fix) -> bool {
    let Some(tried) = catching_try(call) else {
        return false;
    };
    let catches: Vec<Catch> = children(tried)
        .into_iter()
        .filter(|part| part.kind() == "catch_clause")
        .map(|clause| Catch::of(context, clause))
        .collect();
    let Some(last) = catches.last() else { return false };
    let caught = catches.iter().flat_map(|catch| &catch.alternatives);
    if !unhandled(context, caught.map(|(_, name)| name)).is_empty() {
        *fix = last
            .widened_union(context, std::mem::take(fix))
            .unwrap_or_else(|fix| handled(context, &catches, last, fix));
    }
    true
}

/// The nearest `try` with a `catch` around a node, unless a `catch` block is nearer.
fn catching_try(node: Node) -> Option<Node> {
    let is_catch = |part: &Node| part.kind() == "catch_clause";
    std::iter::successors(parent(node), |up| parent(*up))
        .find(|up| is_catch(up) || up.kind().starts_with("try_") && children(*up).iter().any(is_catch))
        .filter(|found| !is_catch(found))
}

/// Handles the exceptions left open: in the `catch` clauses for reflective ones when all do the same, else in one more.
fn handled(context: &Context, catches: &[Catch], last: &Catch, fix: Fix) -> Fix {
    let reflective: Vec<&Catch> = catches.iter().filter(|catch| catch.is_reflective(context)).collect();
    let mut blocks: Vec<&str> = reflective
        .iter()
        .filter_map(|catch| catch.clause.child_by_field_name("body"))
        .map(|body| context.text(body))
        .collect();
    blocks.sort_unstable();
    blocks.dedup();
    let ([first, others @ ..], [_]) = (reflective.as_slice(), blocks.as_slice()) else {
        let name = last.variable(context);
        let text = format!(
            "catch (ReflectiveOperationException {name}) {{ throw new LinkageError({name}.getMessage(), {name}); }}"
        );
        return fix.insert(last.clause.end_byte(), text);
    };
    let mut calls_new_instance = false;
    walk(first.clause, |inner| {
        calls_new_instance |= is_new_instance(context, inner);
    });
    if calls_new_instance {
        return others.last().unwrap_or(first).widened(fix);
    }
    others.iter().fold(first.widened(fix), |fix, catch| {
        fix.delete(catch.clause.start_byte(), catch.clause.end_byte())
    })
}

/// A `catch` clause with the types it catches.
struct Catch<'t> {
    clause: Node<'t>,
    parameter: Node<'t>,
    union: Node<'t>,
    alternatives: Vec<(Node<'t>, String)>,
}

impl<'t> Catch<'t> {
    fn of(context: &Context, clause: Node<'t>) -> Self {
        let part = |holder: Node<'t>, kind: &str| {
            let mut parts = children(holder).into_iter();
            parts.find(|part| part.kind() == kind).unwrap_or(holder)
        };
        let parameter = part(clause, "catch_formal_parameter");
        let union = part(parameter, "catch_type");
        let alternatives = named_children(union)
            .into_iter()
            .filter(|part| !part.kind().ends_with("comment"))
            .filter_map(|part| class_name(context.resolver.type_node(part)).map(|name| (part, name)))
            .collect();
        Self {
            clause,
            parameter,
            union,
            alternatives,
        }
    }

    fn is_reflective(&self, context: &Context) -> bool {
        let mut names = self.alternatives.iter().map(|(_, name)| name);
        !self.alternatives.is_empty() && names.all(|name| subtype(context, name, REFLECTIVE))
    }

    fn variable<'c>(&self, context: &'c Context) -> &'c str {
        let name = self.parameter.child_by_field_name("name");
        name.map_or("e", |name| context.text(name))
    }

    fn widened(&self, fix: Fix) -> Fix {
        let (start, end) = (self.union.start_byte(), self.union.end_byte());
        fix.and(start, end, "ReflectiveOperationException")
    }

    /// Puts the common superclass in place of the reflective exceptions of a union; gives the fix back unchanged when
    /// there is no union with one.
    fn widened_union(&self, context: &Context, fix: Fix) -> Result<Fix, Fix> {
        let is_reflective = |name: &str| subtype(context, name, REFLECTIVE);
        if self.alternatives.len() < 2 || !self.alternatives.iter().any(|(_, name)| is_reflective(name)) {
            return Err(fix);
        }
        let mut seen: Vec<&str> = Vec::new();
        for (part, name) in &self.alternatives {
            let shown = if is_reflective(name) {
                "ReflectiveOperationException"
            } else {
                context.text(*part)
            };
            if !seen.contains(&shown) {
                seen.push(shown);
            }
        }
        Ok(fix.and(self.union.start_byte(), self.union.end_byte(), seen.join(" | ")))
    }
}

fn fix_throws(context: &Context, call: Node, fix: &mut Fix) {
    let Some(method) = crate::engine::source::ancestor(
        call,
        &[
            "method_declaration",
            "constructor_declaration",
            "compact_constructor_declaration",
        ],
    ) else {
        return;
    };
    let Some(clause) = children(method).into_iter().find(|part| part.kind() == "throws") else {
        return;
    };
    let listed: Vec<Node> = named_children(clause)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect();
    let Some(last) = listed.last() else { return };
    let handlers: Vec<String> = listed
        .iter()
        .filter_map(|part| class_name(context.resolver.type_node(*part)))
        .collect();
    let left = unhandled(context, handlers.iter());
    if left.is_empty() {
        return;
    }
    let mut names: Vec<&str> = left
        .iter()
        .map(|name| name.rsplit('.').next().unwrap_or(name))
        .collect();
    names.sort_unstable();
    *fix = std::mem::take(fix)
        .insert(last.end_byte(), format!(", {}", names.join(", ")))
        .with_imports();
}

pub fn class_new_instance(context: &Context, node: Node) {
    if node.tag() != "method_invocation" || !is_new_instance(context, node) {
        return;
    }
    let Some(receiver) = node.child_by_field_name("object") else {
        return;
    };
    let mut fix = Fix::replace(
        receiver.end_byte(),
        node.end_byte(),
        ".getDeclaredConstructor().newInstance()",
    );
    if !fix_exceptions(context, node, &mut fix) {
        fix_throws(context, node, &mut fix);
    }
    let at = node
        .child_by_field_name("arguments")
        .map_or(node.start_byte(), |list| list.start_byte());
    context.report_fixed("ClassNewInstance", node, at, MESSAGE, &[fix]);
}
