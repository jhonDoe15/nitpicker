//! The closed sets that sealed Java types make.
use super::super::model::{ClosedSet, last};
use super::{Source, TYPES, children};
use tree_sitter::Node;

fn is_sealed(source: &Source, node: Node) -> bool {
    children(node)
        .into_iter()
        .filter(|part| part.kind() == "modifiers")
        .any(|part| source.of(part).split_whitespace().any(|word| word == "sealed"))
}

fn bare(written: &str) -> &str {
    last(written.split('<').next().unwrap_or(written)).trim()
}

/// The names of the types that a declaration extends or implements.
fn parents(source: &Source, node: Node) -> Vec<String> {
    let clauses = children(node).into_iter().filter(|part| {
        matches!(part.kind(), "superclass" | "super_interfaces" | "extends_interfaces")
    });
    let listed = clauses.flat_map(children).flat_map(|part| match part.kind() {
        "type_list" => children(part),
        _ => vec![part],
    });
    listed.map(|part| bare(source.of(part)).to_string()).collect()
}

/// What `permits` lists or, without it, the types of the file that name the sealed one.
pub fn set(source: &Source, declaration: Node, root: Node) -> Option<ClosedSet> {
    if !is_sealed(source, declaration) {
        return None;
    }
    let own = source.of(declaration.child_by_field_name("name")?);
    let permits = children(declaration).into_iter().find(|part| part.kind() == "permits");
    let members: Vec<String> = match permits {
        Some(permits) => {
            let list = children(permits).into_iter().flat_map(children);
            list.map(|part| bare(source.of(part)).to_string()).collect()
        }
        None => {
            let (mut found, mut open) = (Vec::new(), vec![root]);
            while let Some(node) = open.pop() {
                if TYPES.contains(&node.kind()) && parents(source, node).iter().any(|parent| parent == own) {
                    found.extend(node.child_by_field_name("name").map(|name| source.of(name).to_string()));
                }
                open.extend(children(node));
            }
            found.sort_unstable();
            found
        }
    };
    let (name, file) = (source.path(declaration)?, source.file.to_string());
    Some(ClosedSet { name, members, file, qualified: false, tag: None })
}
