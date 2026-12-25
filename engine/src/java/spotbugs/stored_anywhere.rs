//! Which files of the run store into a field, and which fields code stores into outside constructors and initializers.
//! Both need every file, so one pass reads them on all threads before the first file is checked.
use super::dumb::ranges;
use super::values::conditions;
use super::{Context, fields, nulls};
use crate::engine::guard;
use crate::engine::source::{named_children, parent, walk};
use crate::java::Java;
use crate::java::types::expr::unwrap;
use crate::java::types::project::{FieldStores, JavaProject};
use crate::java::types::scope::{FileScope, Resolver};
use rayon::prelude::*;
use tree_sitter::Node;

type Key = (String, String);

const MEMBERS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "lambda_expression",
    "static_initializer",
    "field_declaration",
    "block",
];
const BUILDING: &[&str] = &[
    "constructor_declaration",
    "compact_constructor_declaration",
    "field_declaration",
    "block",
];

struct Stored {
    path: String,
    written: Vec<Key>,
    rewritten: Vec<Key>,
}

/// Whether a selected pattern may ask: useless conditions, index ranges and nulls do.
fn asks(selected: Option<Vec<String>>) -> bool {
    let asking = |name: &String| {
        let name = name.as_str();
        name.starts_with("NP_")
            || name.starts_with("RCN_")
            || conditions::PATTERNS.contains(&name)
            || ranges::PATTERNS.contains(&name)
    };
    selected.is_none_or(|names| names.iter().any(asking))
}

/// Reads the files when a selected pattern may ask. When the pass fails on one, nothing is kept: the check that asks
/// first reads them again and fails there, so that its file is left to the caller.
pub fn prepare(project: &JavaProject, elsewhere: &nulls::Elsewhere) {
    if !asks(crate::java::selection::of(&project.request, "_SpotBugs")) {
        return;
    }
    let read = |path: &&String| guard::file("field stores", path, || in_file(path, project, elsewhere));
    if let Ok(files) = paths(project).par_iter().map(read).collect::<Result<Vec<_>, _>>() {
        let _ = project.stores.set(merged(files.into_iter().flatten().collect()));
    }
}

/// The path of one file of each run that asked, and whether the answer was there.
#[cfg(test)]
static ASKED: std::sync::Mutex<Vec<(String, bool)>> = std::sync::Mutex::new(Vec::new());

pub fn stores<'a>(project: &'a JavaProject, elsewhere: &nulls::Elsewhere) -> &'a FieldStores {
    #[cfg(test)]
    ASKED.lock().unwrap().extend(
        paths(project)
            .first()
            .map(|path| (path.to_string(), project.stores.get().is_some())),
    );
    project.stores.get_or_init(|| {
        merged(
            paths(project)
                .into_iter()
                .filter_map(|path| in_file(path, project, elsewhere))
                .collect(),
        )
    })
}

fn paths(project: &JavaProject) -> Vec<&String> {
    let mut paths: Vec<&String> = project.sources.values().collect();
    paths.sort();
    paths.dedup();
    paths
}

fn merged(files: Vec<Stored>) -> FieldStores {
    let mut all = FieldStores::default();
    for file in files {
        for key in file.written {
            all.writers.entry(key).or_default().insert(file.path.clone());
        }
        all.rewritten.extend(file.rewritten);
    }
    all
}

/// A store through an unknown class is kept under the class `?`. `(counted)++` changes a field but does not count as
/// a store into it.
fn in_file(path: &str, project: &JavaProject, elsewhere: &nulls::Elsewhere) -> Option<Stored> {
    let file = crate::engine::runner::parse(&path.into(), &Java)?;
    let scope = FileScope::of(&file);
    let resolver = Resolver::new(&project.index, &file, &scope);
    let (context, _) = Context::of(&resolver, project, elsewhere, Some(Vec::new()));
    let (mut written, mut rewritten) = (Vec::new(), Vec::new());
    walk(file.tree.root_node(), |node| {
        let (plain, any) = match node.kind() {
            "assignment_expression" => {
                let left = node.child_by_field_name("left");
                (left, left)
            }
            "update_expression" => {
                let parts = named_children(node);
                (
                    parts
                        .iter()
                        .copied()
                        .find(|part| matches!(part.kind(), "identifier" | "field_access")),
                    parts.first().copied(),
                )
            }
            _ => return,
        };
        written.extend(plain.and_then(|target| stored_key(&context, target)));
        if member(node).is_some_and(|member| !BUILDING.contains(&member.kind())) {
            rewritten.extend(any.and_then(|target| stored_key(&context, target)));
        }
    });
    Some(Stored {
        path: file.path.clone(),
        written,
        rewritten,
    })
}

fn stored_key(context: &Context, target: Node) -> Option<Key> {
    let target = unwrap(target);
    fields::field_key(context, target).or_else(|| {
        let field = target
            .child_by_field_name("field")
            .filter(|_| target.kind() == "field_access")?;
        Some(("?".to_string(), context.text(field).to_string()))
    })
}

/// The innermost method, constructor, lambda, field or initializer around a node.
fn member(node: Node) -> Option<Node> {
    let mut at = parent(node);
    while let Some(holder) = at {
        let initializer =
            holder.kind() != "block" || parent(holder).is_some_and(|around| around.kind() == "class_body");
        if MEMBERS.contains(&holder.kind()) && initializer {
            return Some(holder);
        }
        at = parent(holder);
    }
    None
}

#[cfg(test)]
mod tests;
