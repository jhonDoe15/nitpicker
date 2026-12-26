//! Names written with dots, and the classes they stand for.
use super::super::Context;
use crate::engine::source::{ancestor, children};
use tree_sitter::Node;

pub const CHAINS: &[&str] = &["scoped_type_identifier", "scoped_identifier", "field_access"];
pub const BAD_NESTED: &[&str] = &[
    "Builder",
    "BuilderFactory",
    "Callback",
    "Class",
    "Enum",
    "Factory",
    "Type",
    "Key",
    "Id",
    "Provider",
];

/// The dotted text of a name, leaving out type-use annotations such as the one in `java.util.@Nullable List`.
fn without_annotations(context: &Context, node: Node) -> String {
    let mut text = String::new();
    let mut at = node.start_byte();
    for part in children(node)
        .into_iter()
        .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"))
    {
        text.push_str(&context.file.text[at..part.start_byte()]);
        at = part.end_byte();
    }
    text.push_str(&context.file.text[at..node.end_byte()]);
    text
}

pub fn dotted(context: &Context, node: Node) -> Option<String> {
    let text: String = if node.kind() == "scoped_type_identifier" {
        without_annotations(context, node)
            .chars()
            .filter(|letter| !letter.is_whitespace())
            .collect()
    } else {
        context
            .text(node)
            .chars()
            .filter(|letter| !letter.is_whitespace())
            .collect()
    };
    let plain = !text.is_empty()
        && text.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|letter| letter.is_alphanumeric() || matches!(letter, '_' | '$'))
        });
    plain.then_some(text)
}

pub fn chain_class(context: &Context, node: Node) -> Option<String> {
    if !CHAINS.contains(&node.kind()) {
        return None;
    }
    let name = dotted(context, node)?;
    let first = name.split('.').next().unwrap_or_default();
    let leftmost = {
        let mut at = node;
        while let Some(inner) = at.named_child(0).filter(|_| CHAINS.contains(&at.kind())) {
            at = inner;
        }
        at
    };
    let typed = node.kind() == "scoped_type_identifier";
    if !typed && context.resolver.is_variable(leftmost, first) {
        return None;
    }
    qualified_class(context, node, &name)
}

/// The class a dotted name written in the scope of `node` stands for, unless its first part is itself a visible class.
pub fn qualified_class(context: &Context, node: Node, name: &str) -> Option<String> {
    let first = name.split('.').next().unwrap_or_default();
    if context.resolver.class_name(node, first).is_some() {
        return None;
    }
    let index = context.resolver.index;
    let parts: Vec<&str> = name.split('.').collect();
    let top = (1..=parts.len()).find(|count| index.has(&parts[..*count].join(".")))?;
    let mut class = parts[..top].join(".");
    for part in &parts[top..] {
        class = index
            .lineage(&class)
            .iter()
            .map(|above| format!("{above}.{part}"))
            .find(|candidate| index.has(candidate))?;
    }
    Some(class)
}

/// What a simple name means where the node stands: a variable hides a class; a resource is not seen in its own
/// declaration.
pub fn meaning(context: &Context, at: Node, name: &str) -> Option<String> {
    let seen_from = ancestor(at, &["resource", "block"])
        .filter(|holder| holder.kind() == "resource")
        .unwrap_or(at);
    if context.resolver.is_variable(seen_from, name) {
        return Some(String::new());
    }
    let class = context.resolver.class_name(at, name)?;
    let scope = context.resolver.scope;
    let starred = !scope.single.contains_key(name)
        && class
            .strip_suffix(name)
            .is_some_and(|package| scope.on_demand.iter().any(|other| format!("{other}.") == package))
        && class != format!("java.lang.{name}")
        && context.resolver.index.has(&format!("java.lang.{name}"));
    Some(if starred { String::new() } else { class })
}

/// Where a finding on a name is reported: at the last `.` of a chain, else where the name starts.
pub fn position(at: Node) -> usize {
    if !CHAINS.contains(&at.kind()) {
        return at.start_byte();
    }
    children(at)
        .into_iter()
        .rfind(|part| part.kind() == ".")
        .map_or(at.start_byte(), |dot| dot.start_byte())
}

/// The class a name or a dotted chain stands for, with the name as written.
pub fn named_class(context: &Context, node: Node) -> Option<(String, String)> {
    if let Some(known) = context.named.borrow().get(&node.id()) {
        return known.clone();
    }
    let found = read_named_class(context, node);
    context.named.borrow_mut().insert(node.id(), found.clone());
    found
}

fn read_named_class(context: &Context, node: Node) -> Option<(String, String)> {
    let written = dotted(context, node)?;
    let first = written.split('.').next().unwrap_or_default();
    let index = context.resolver.index;
    let parts: Vec<&str> = written.split('.').collect();
    let (mut class, rest) = if let Some(class) = context.resolver.class_name(node, first).filter(|name| index.has(name))
    {
        (class, &parts[1..])
    } else {
        let top = (1..=parts.len()).find(|count| index.has(&parts[..*count].join(".")))?;
        (parts[..top].join("."), &parts[top..])
    };
    let mut leftmost = node;
    while let Some(inner) = leftmost.named_child(0).filter(|_| CHAINS.contains(&leftmost.kind())) {
        leftmost = inner;
    }
    if context.resolver.is_variable(leftmost, first) {
        return None;
    }
    for part in rest {
        class = index
            .lineage(&class)
            .iter()
            .map(|above| format!("{above}.{part}"))
            .find(|candidate| index.has(candidate))?;
    }
    Some((written, class))
}
