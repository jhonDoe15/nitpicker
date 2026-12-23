//! A read of the system clock that only measures how long something took, or waits for a deadline, stays: a fixed
//! test clock would stop either from moving.
use super::flow;
use crate::engine::source::{SourceFile, parent, walk};
use crate::java::types::expr::Receiver;
use crate::java::types::scope::Resolver;
use std::collections::HashSet;
use tree_sitter::Node;

const COMBINES: &[&str] = &["-", "<", ">", "<=", ">="];

/// Names of the class's variables, fields and parameters that hold a reading of the system clock.
pub struct Derived {
    names: HashSet<String>,
    passed: Vec<(String, String)>,
}

pub fn is_read(file: &SourceFile, resolver: &Resolver, node: Node) -> bool {
    let called = |name: &str| matches!(name, "currentTimeMillis" | "nanoTime");
    node.kind() == "method_invocation"
        && node.child_by_field_name("name").is_some_and(|name| called(file.text_of(name)))
        && node
            .child_by_field_name("object")
            .is_some_and(|object| matches!(resolver.receiver(object), Some(Receiver::Static(class)) if class == "java.lang.System"))
}

fn target<'f>(file: &'f SourceFile, node: Node) -> Option<&'f str> {
    let name = match node.kind() {
        "variable_declarator" => node.child_by_field_name("name")?,
        "assignment_expression" => {
            let left = node.child_by_field_name("left")?;
            left.child_by_field_name("field").unwrap_or(left)
        }
        _ => return None,
    };
    Some(file.text_of(name))
}

fn operator<'f>(file: &'f SourceFile, node: Node) -> &'f str {
    node.child_by_field_name("operator").map(|operator| file.text_of(operator)).unwrap_or_default()
}

impl Derived {
    pub fn of(file: &SourceFile, resolver: &Resolver, body: Node) -> Derived {
        let mut names = HashSet::new();
        walk(body, |node| {
            let value = node.child_by_field_name("value").or_else(|| node.child_by_field_name("right"));
            let Some((name, value)) = target(file, node).zip(value) else { return };
            let mut read = false;
            walk(value, |part| read |= is_read(file, resolver, part));
            if read {
                names.insert(name.to_string());
            }
        });
        let passed = flow::passed(file, resolver, body, &mut names);
        Derived { names, passed }
    }

    fn reached<'d>(&'d self, name: &'d str) -> Vec<&'d str> {
        let mut reached = vec![name];
        let mut at = 0;
        while at < reached.len() {
            for (from, to) in &self.passed {
                if from == reached[at] && !reached.contains(&to.as_str()) {
                    reached.push(to);
                }
            }
            at += 1;
        }
        reached
    }

    fn holds(&self, file: &SourceFile, node: Node) -> bool {
        let mut found = false;
        walk(node, |part| {
            found |= part.kind() == "identifier" && self.names.contains(file.text_of(part));
            found |= part.kind() == "method_invocation"
                && part.child_by_field_name("name").is_some_and(|name| matches!(file.text_of(name), "currentTimeMillis" | "nanoTime"));
        });
        found
    }

    /// The reading is compared with, or subtracted from, another reading: directly, or through the name it is kept in.
    pub fn only_measures(&self, file: &SourceFile, read: Node) -> bool {
        let mut at = read;
        while let Some(up) = parent(at) {
            if up.kind() == "binary_expression" && COMBINES.contains(&operator(file, up)) {
                let (left, right) = (up.child_by_field_name("left"), up.child_by_field_name("right"));
                let other = if left.is_some_and(|left| left.id() == at.id()) { right } else { left };
                if other.is_some_and(|other| self.holds(file, other)) {
                    return true;
                }
            }
            if let Some(name) = target(file, up) {
                return self.compared(file, up, name);
            }
            if up.kind() == "argument_list" && parent(up).is_some_and(|call| flow::parameters(file, call, at).iter().any(|name| self.compared(file, up, name))) {
                return true;
            }
            if matches!(up.kind(), "block" | "method_declaration") {
                return false;
            }
            at = up;
        }
        false
    }

    fn compared(&self, file: &SourceFile, held: Node, name: &str) -> bool {
        let mut root = held;
        while let Some(up) = parent(root).filter(|up| !matches!(up.kind(), "program")) {
            root = up;
        }
        let mut found = false;
        let aliases = self.reached(name);
        walk(root, |node| {
            if node.kind() != "binary_expression" || !COMBINES.contains(&operator(file, node)) {
                return;
            }
            let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else { return };
            let names = |part: Node| {
                let mut found = false;
                walk(part, |inner| found |= inner.kind() == "identifier" && aliases.contains(&file.text_of(inner)));
                found
            };
            found |= names(left) && self.holds(file, right) || names(right) && self.holds(file, left);
        });
        found
    }
}
