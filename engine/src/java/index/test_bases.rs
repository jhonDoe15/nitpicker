use super::query::{Answer, View};
use super::settle::binary_name;
use super::summary::Type;
use crate::engine::nodes::sitter::below_root;
use crate::engine::source::walk;
use serde_json::{Value, json};
use std::path::Path;

const NAME_ENDS: [&str; 3] = ["Test", "Tests", "TestCase"];
const INTERFACE_OR_ABSTRACT: u32 = 0x0200 | 0x0400;

/// The lines of classes named like a test that a class of another module extends: a test runner runs what extends
/// them, so having no test of their own is no mistake.
pub fn shared_test_bases(view: &View) -> Vec<Value> {
    let mut found = Vec::new();
    for (id, module) in &view.index.modules {
        for owner in module.types.iter().filter(|owner| named_like_test(view, owner)) {
            let Some(source) = owner.source.as_deref() else {
                continue;
            };
            if extended_outside(view, id, owner) {
                let line = line_of(source, view.index.names.text(owner.name));
                found.extend(line.map(|line| json!({ "source": source, "line": line })));
            }
        }
    }
    found.sort_by_cached_key(Value::to_string);
    found
}

fn named_like_test(view: &View, owner: &Type) -> bool {
    let name = view.index.names.text(owner.name);
    let simple = name.rsplit('/').next().unwrap_or(name);
    owner.access & INTERFACE_OR_ABSTRACT == 0
        && !simple.contains('$')
        && (simple.starts_with("Test") || NAME_ENDS.iter().any(|end| simple.ends_with(end)))
}

fn extended_outside(view: &View, module: &str, owner: &Type) -> bool {
    let Answer::Known(below) = view.subtypes(owner.name) else {
        return false;
    };
    below
        .iter()
        .any(|name| view.module_of(*name).is_some_and(|other| other != module))
}

fn line_of(source: &Path, owner: &str) -> Option<usize> {
    let file = crate::engine::runner::parse(&source.to_path_buf(), &crate::java::Java)?;
    let mut found = None;
    walk(below_root(file.tree.root_node(), "program"), |node| {
        if found.is_none() && node.kind() == "class_declaration" {
            let name = node.child_by_field_name("name");
            found = name
                .filter(|name| binary_name(&file, *name) == owner)
                .map(|name| file.line(name));
        }
    });
    found
}
