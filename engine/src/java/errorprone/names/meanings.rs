//! SameNameButDifferent: one name for several classes in a file.
use super::super::fixes::Fix;
use super::super::{Context, namefixes};
use super::chains::{CHAINS, named_class, position};
use super::uses::{Uses, holder, is_qualifier};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, parent, walk};
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

const CLASSES: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

/// The qualified name javac prints for a class: a local class and the classes inside it are named from the local
/// class's simple name.
fn javac_qualified_name(class: &str) -> String {
    let parts: Vec<&str> = class.split('.').collect();
    match parts
        .iter()
        .rposition(|part| part.starts_with(|first: char| first.is_ascii_digit()))
    {
        Some(at) => std::iter::once(parts[at].trim_start_matches(|digit: char| digit.is_ascii_digit()))
            .chain(parts[at + 1..].iter().copied())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("."),
        None => class.to_string(),
    }
}

/// The body of the class around a use, an anonymous one too.
fn body_around(at: Node) -> Option<Node> {
    let mut holder = parent(at);
    while let Some(node) = holder {
        if CLASSES.contains(&node.kind()) {
            return node.child_by_field_name("body");
        }
        if node.kind() == "class_body"
            && parent(node).is_some_and(|above| matches!(above.kind(), "object_creation_expression" | "enum_constant"))
        {
            return Some(node);
        }
        holder = parent(node);
    }
    None
}

/// Whether a use names a class that the class around it could also see by that name: a qualified use always does,
/// a simple name does when it is found from that class's own scope, which does not see the method-local classes inside.
fn shadows(context: &Context, at: Node, written: &str) -> bool {
    if CHAINS.contains(&at.kind()) {
        return true;
    }
    let Some(body) = body_around(at) else { return false };
    let resolver = context.resolver;
    let found = |body: Node| {
        let brace = children(body).into_iter().next()?;
        let class = resolver
            .class_name(brace, written)
            .filter(|class| resolver.index.has(class));
        Some((class, resolver.is_variable(brace, written)))
    };
    let own = body
        .parent()
        .and_then(|class| resolver.scope.names.get(&class.id()))
        .cloned()
        .unwrap_or_default();
    match found(body) {
        Some((_, true)) => true,
        Some((Some(class), _))
            if javac_qualified_name(&class) == class || class == own || class.starts_with(&format!("{own}.")) =>
        {
            true
        }
        Some((Some(_), _)) => outer_body(context, body)
            .and_then(found)
            .is_some_and(|(class, variable)| class.is_some() || variable),
        _ => false,
    }
}

/// The body of the nearest class around a body that is not a local or anonymous class: the scope a class's own scope
/// falls back to when the method-local classes around it are left out.
fn outer_body<'t>(context: &Context, body: Node<'t>) -> Option<Node<'t>> {
    let mut at = body.parent()?.parent();
    while let Some(node) = at {
        let named = context.resolver.scope.names.get(&node.id());
        if node.kind() != "object_creation_expression" && named.is_some_and(|name| javac_qualified_name(name) == *name)
        {
            return node.child_by_field_name("body");
        }
        at = node.parent();
    }
    None
}

/// What a name of the file says and the class it stands for, where the check looks at it.
fn read(context: &Context, part: Node) -> Option<(String, String)> {
    let holder = holder(part, &["import_declaration", "package_declaration"])?;
    let chain = CHAINS.contains(&part.tag());
    if is_qualifier(context, holder) || !chain && context.text(part) == "Builder" {
        return None;
    }
    let (written, class) = named_class(context, part)?;
    let is_own =
        !chain && enclosing_type(context.file, context.resolver.scope, part).as_deref() == Some(class.as_str());
    (!is_own && !context.suppressed("SameNameButDifferent", part)).then_some((written, class))
}

pub fn same_name_but_different(context: &Context, node: Node) {
    if node.tag() != "program" {
        return;
    }
    let mut names = Uses::default();
    walk(node, |part| {
        if let Some((written, class)) = read(context, part) {
            names.add(written, class, part);
        }
    });
    for written in &names.order {
        let row = &names.rows[written];
        if row.len() < 2 {
            continue;
        }
        let row: Vec<&(String, Vec<Node>)> = row
            .iter()
            .filter(|(_, uses)| uses.iter().any(|at| shadows(context, *at, written)))
            .collect();
        if row.len() >= 2 {
            report(context, written, &row);
        }
    }
}

fn report(context: &Context, written: &str, row: &[&(String, Vec<Node>)]) {
    let classes: Vec<String> = row.iter().map(|(class, _)| javac_qualified_name(class)).collect();
    let message = format!(
        "The name `{written}` refers to [{}] within this file. It may be confusing to have the same name refer to multiple types. Consider qualifying them for clarity.",
        classes.join(", ")
    );
    let uses = || {
        row.iter()
            .flat_map(|(class, uses)| uses.iter().map(move |at| (class, *at)))
    };
    let mut imports = false;
    let mut fix = Fix::new();
    for (class, at) in uses() {
        fix = namefixes::qualify(context, fix, at, class, written, &mut imports);
    }
    let fix = [if imports { fix.with_imports() } else { fix }];
    for (_, at) in uses() {
        context.report_fixed("SameNameButDifferent", at, position(at), &message, &fix);
    }
}
