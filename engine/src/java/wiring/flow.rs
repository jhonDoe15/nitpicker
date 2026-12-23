//! A reading handed to another method of the class is still a reading in that method's parameter.
use super::time::is_read;
use crate::engine::source::{SourceFile, children, walk};
use crate::java::types::scope::Resolver;
use std::collections::HashSet;
use tree_sitter::Node;

fn named(list: Node) -> Vec<Node> {
    children(list).into_iter().filter(|part| part.is_named() && !part.kind().ends_with("comment")).collect()
}

/// The class's methods that a call on itself can mean, by name and argument count.
fn callees<'t>(file: &SourceFile, call: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    if call.kind() != "method_invocation" || call.child_by_field_name("object").is_some_and(|object| object.kind() != "this") {
        return found;
    }
    let (Some(name), Some(list)) = (call.child_by_field_name("name"), call.child_by_field_name("arguments")) else { return found };
    let count = named(list).len();
    let mut root = call;
    while let Some(up) = crate::engine::source::parent(root) {
        root = up;
    }
    walk(root, |node| {
        let same = node.kind() == "method_declaration"
            && node.child_by_field_name("name").is_some_and(|it| file.text_of(it) == file.text_of(name))
            && node.child_by_field_name("parameters").is_some_and(|parameters| named(parameters).len() == count);
        if same {
            found.push(node);
        }
    });
    found
}

/// The names of the parameters that receive `argument` of `call`.
pub fn parameters(file: &SourceFile, call: Node, argument: Node) -> Vec<String> {
    let Some(list) = call.child_by_field_name("arguments") else { return Vec::new() };
    let Some(index) = named(list).iter().position(|it| it.id() == argument.id()) else { return Vec::new() };
    let received = |method: &Node| {
        let parameter = named(method.child_by_field_name("parameters")?)[index];
        Some(file.text_of(parameter.child_by_field_name("name")?).to_string())
    };
    callees(file, call).iter().filter_map(received).collect()
}

/// Adds the parameters that readings are handed to, and returns which name each one came from.
pub fn passed(file: &SourceFile, resolver: &Resolver, body: Node, names: &mut HashSet<String>) -> Vec<(String, String)> {
    let mut passed: Vec<(String, String)> = Vec::new();
    loop {
        let before = passed.len();
        walk(body, |call| {
            if call.kind() != "method_invocation" {
                return;
            }
            let Some(list) = call.child_by_field_name("arguments") else { return };
            for argument in named(list) {
                let from = match argument.kind() {
                    "identifier" if names.contains(file.text_of(argument)) => file.text_of(argument).to_string(),
                    _ if is_read(file, resolver, argument) => String::new(),
                    _ => continue,
                };
                for parameter in parameters(file, call, argument) {
                    if !passed.iter().any(|(old, to)| *old == from && *to == parameter) {
                        names.insert(parameter.clone());
                        passed.push((from.clone(), parameter));
                    }
                }
            }
        });
        if passed.len() == before {
            return passed;
        }
    }
}
