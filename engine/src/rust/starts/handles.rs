//! What becomes of the handle a spawn returns.
use crate::engine::source::{SourceFile, named_children, parent};
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fate {
    Dropped,
    /// Stored in a field, or aborted.
    Kept,
    /// Awaited, joined, returned or passed on.
    Handed,
}

const UNWRAPPING: &[&str] = &["expect", "unwrap"];
const DISCARDING: &[&str] = &["drop", "forget"];
/// Methods that look at a handle and leave the work as it was.
const LOOKING: &[&str] = &["is_finished", "thread", "id", "abort_handle"];

fn field<'f>(file: &'f SourceFile, access: Node) -> &'f str {
    access
        .child_by_field_name("field")
        .map_or("", |name| file.text_of(name))
}

fn is(node: Node, name: &str, parent: Node) -> bool {
    parent.child_by_field_name(name) == Some(node)
}

/// The method called on the value, with the call.
fn method<'f, 't>(file: &'f SourceFile, value: Node<'t>) -> Option<(&'f str, Node<'t>)> {
    let access = parent(value).filter(|access| access.kind() == "field_expression" && is(value, "value", *access))?;
    let call = parent(access).filter(|call| call.kind() == "call_expression" && is(access, "function", *call))?;
    Some((field(file, access), call))
}

fn discards(file: &SourceFile, arguments: Node) -> bool {
    let Some(call) = parent(arguments).filter(|call| call.kind() == "call_expression") else {
        return false;
    };
    let name = call
        .child_by_field_name("function")
        .map_or("", |function| file.text_of(function));
    DISCARDING.contains(&name.rsplit("::").next().unwrap_or(name))
}

/// What one read of the bound handle does with it; `None` when it only looks.
fn read(file: &SourceFile, used: Node) -> Option<Fate> {
    if let Some((name, _)) = method(file, used) {
        return match name {
            "abort" => Some(Fate::Kept),
            name if LOOKING.contains(&name) => None,
            _ => Some(Fate::Handed),
        };
    }
    let dropped = parent(used).is_some_and(|holder| holder.kind() == "arguments" && discards(file, holder));
    Some(if dropped { Fate::Dropped } else { Fate::Handed })
}

fn mentions<'t>(file: &SourceFile, root: Node<'t>, name: &str, found: &mut Vec<Node<'t>>) {
    let shorthand = root.kind() == "shorthand_field_identifier";
    if (root.kind() == "identifier" || shorthand) && file.text_of(root) == name {
        found.push(root);
    }
    let mut cursor = root.walk();
    for child in root.children(&mut cursor) {
        mentions(file, child, name, found);
    }
}

/// The fate of a handle bound by `let`: the strongest thing any later read of the name does.
fn bound(file: &SourceFile, declaration: Node) -> Fate {
    let Some(pattern) = declaration.child_by_field_name("pattern") else {
        return Fate::Handed;
    };
    let text = file.text_of(pattern);
    if text == "_" {
        return Fate::Dropped;
    }
    if pattern.kind() != "identifier" {
        return Fate::Handed;
    }
    let Some(block) = parent(declaration) else {
        return Fate::Handed;
    };
    let mut reads = Vec::new();
    for later in named_children(block)
        .into_iter()
        .filter(|each| each.start_byte() >= declaration.end_byte())
    {
        mentions(file, later, text, &mut reads);
    }
    let fates: Vec<Fate> = reads.into_iter().filter_map(|used| read(file, used)).collect();
    [Fate::Handed, Fate::Kept]
        .into_iter()
        .find(|fate| fates.contains(fate))
        .unwrap_or(Fate::Dropped)
}

pub fn fate(file: &SourceFile, spawn: Node) -> Fate {
    let mut node = spawn;
    while let Some(holder) = parent(node) {
        if let Some((name, call)) = method(file, node) {
            match name {
                name if UNWRAPPING.contains(&name) => node = call,
                "abort" => return Fate::Kept,
                name if LOOKING.contains(&name) => node = call,
                _ => return Fate::Handed,
            }
            continue;
        }
        match holder.kind() {
            "try_expression" | "parenthesized_expression" => node = holder,
            "expression_statement" => return Fate::Dropped,
            "let_declaration" => return bound(file, holder),
            "arguments" => {
                return if discards(file, holder) {
                    Fate::Dropped
                } else {
                    Fate::Handed
                };
            }
            "assignment_expression" => {
                let left = holder.child_by_field_name("left");
                return match left.map(|left| (left.kind(), file.text_of(left))) {
                    Some((_, "_")) => Fate::Dropped,
                    Some(("field_expression" | "index_expression", _)) => Fate::Kept,
                    _ => Fate::Handed,
                };
            }
            _ => return Fate::Handed,
        }
    }
    Fate::Handed
}
