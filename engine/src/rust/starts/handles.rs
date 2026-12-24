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

const DISCARDING: &[&str] = &[
    "drop",
    "mem::drop",
    "mem::forget",
    "std::mem::drop",
    "std::mem::forget",
    "core::mem::drop",
    "core::mem::forget",
];
/// Methods that hand the same handle, or its `Result`, on to whatever follows.
const PASSING: &[&str] = &["context", "expect", "map_err", "ok", "unwrap", "with_context"];
/// Calls that only wrap the handle they are given.
const WRAPPING: &[&str] = &["Arc::new", "Box::new", "Ok", "Some"];
/// Methods that put their argument into the collection or slot they are called on.
const STORING: &[&str] = &["insert", "push", "push_back", "replace"];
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

/// The call whose arguments these are, and the path it names.
fn called<'f, 't>(file: &'f SourceFile, arguments: Node<'t>) -> Option<(&'f str, Node<'t>)> {
    let call = parent(arguments).filter(|call| call.kind() == "call_expression")?;
    let name = call
        .child_by_field_name("function")
        .map(|function| file.text_of(function))?;
    Some((name, call))
}

fn discards(file: &SourceFile, arguments: Node) -> bool {
    called(file, arguments).is_some_and(|(name, _)| DISCARDING.contains(&name))
}

/// Whether the call stores its arguments in a field.
fn stores(file: &SourceFile, call: Node) -> bool {
    let access = call.child_by_field_name("function");
    access
        .filter(|access| access.kind() == "field_expression")
        .is_some_and(|access| {
            let receiver = access.child_by_field_name("value");
            STORING.contains(&field(file, access)) && receiver.is_some_and(|value| value.kind() == "field_expression")
        })
}

/// Whether the expression is the value of the one that holds it, as a branch or a block's last expression is.
fn passes_up(node: Node, holder: Node) -> bool {
    match holder.kind() {
        "try_expression" | "parenthesized_expression" | "unsafe_block" | "block" | "else_clause" => true,
        "if_expression" => !is(node, "condition", holder),
        "match_arm" => is(node, "value", holder),
        "match_block" => true,
        "match_expression" => !is(node, "value", holder),
        _ => false,
    }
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
                "abort" => return Fate::Kept,
                name if PASSING.contains(&name) || LOOKING.contains(&name) => node = call,
                _ => return Fate::Handed,
            }
            continue;
        }
        if passes_up(node, holder) {
            node = holder;
            continue;
        }
        match holder.kind() {
            "expression_statement" => return Fate::Dropped,
            "let_declaration" => return bound(file, holder),
            "arguments" => match called(file, holder) {
                Some((name, call)) if WRAPPING.contains(&name) => node = call,
                Some((_, call)) if stores(file, call) => return Fate::Kept,
                _ if discards(file, holder) => return Fate::Dropped,
                _ => return Fate::Handed,
            },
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
