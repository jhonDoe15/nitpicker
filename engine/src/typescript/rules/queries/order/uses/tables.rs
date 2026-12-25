//! `table-names.mts`: the table a query reads or writes, and the name its columns are qualified with.
use super::{first_argument, named};
use crate::typescript::rules::queries::chains::Step;
use crate::typescript::rules::security_values::{call_name, member_name, static_key, string_value, unwrapped};
use crate::typescript::rules::support::declared::{Answers, Declared, Module, declaration_of, exported_constants, imported_from, value_at};
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

const TABLE_STEPS: [&str; 3] = ["selectFrom", "from", "createQueryBuilder"];
type Labels = Arc<HashMap<String, String>>;

/// The labels of the constants that a file exports. A schema file often holds every table, so it is read once for all.
static FILES: LazyLock<Answers<PathBuf, Labels>> = LazyLock::new(Answers::default);

/// The labels of the names that a file exports in another way, by the file and the name of the export.
static LABELS: LazyLock<Answers<(PathBuf, String), Option<String>>> = LazyLock::new(Answers::default);

/// A file, the object it exports, and the name of a table in that object.
pub type Listing = (PathBuf, String, String);

/// The labels of the tables in an object that a file exports.
static LISTED: LazyLock<Answers<Listing, Option<String>>> = LazyLock::new(Answers::default);

const REPOSITORY_CALLS: [&str; 3] = ["getRepository", "getTreeRepository", "withRepository"];

fn is_repository_call(call: Node) -> bool {
    call.is("CallExpression") && call_name(call).is_some_and(|name| REPOSITORY_CALLS.contains(&name.as_str()))
}

fn made_from(call: Node) -> Option<Node> {
    if is_repository_call(call) { call.nodes("arguments").last().copied() } else { first_argument(call) }
}

/// `repositoryOf`: the call that gives the repository of an entity.
pub fn repository_of(node: Node) -> Option<Node> {
    Some(unwrapped(node)).filter(|target| is_repository_call(*target))
}

/// `tableName`: the last part of the name of a table, model or repository, through the call that makes the handle.
pub fn table_name(node: Option<Node>) -> Option<String> {
    let mut target = unwrapped(node?);
    while let Some(inner) = made_from(target).filter(|_| target.is("CallExpression")) {
        target = unwrapped(inner);
    }
    if let Some(text) = string_value(Some(target)) {
        let word = text.trim().split(char::is_whitespace).next().unwrap_or_default();
        return word.rsplit('.').next().map(str::to_string);
    }
    if target.is("MemberExpression") { member_name(target) } else { target.name().map(|name| name.into_owned()) }
}

/// `queriedTable`.
pub fn queried_table(steps: &[Step], root: Node) -> Option<String> {
    match steps.iter().find(|step| named(step, &TABLE_STEPS)) {
        None => table_name(Some(root)),
        Some(step) if named(step, &["createQueryBuilder"]) => table_name(Some(step.object)),
        Some(step) => table_name(first_argument(step.call)),
    }
}

fn is_named(node: Node) -> bool {
    node.is("Identifier") || node.is("MemberExpression")
}

fn label_at(file: &Path, name: Node) -> String {
    format!("{}:{}", file.display(), name.start())
}

fn file_labels(file: &Path) -> Labels {
    let mut labels = HashMap::new();
    exported_constants(file, &mut |name, value| {
        if let Some(id) = value.parent().and_then(|declarator| declarator.node("id")) {
            labels.insert(name, label_at(file, id));
        }
    });
    Arc::new(labels)
}

fn declared_at(module: Module, node: Node) -> Option<String> {
    let mut label = None;
    declaration_of(module, node, &mut |declared| {
        label = match declared {
            Declared::Here(place, definition) => Some(label_at(place.path, definition.name)),
            Declared::Default(place, value) => Some(label_at(place.path, value)),
            _ => None,
        };
    });
    label
}

/// `listing`: the exported object that `schema.users` reads, when it comes from another file.
pub fn listing(module: Module, node: Node) -> Option<Listing> {
    let object = node.node("object").filter(|_| node.is("MemberExpression")).map(unwrapped)?;
    let (file, name) = imported_from(module, object)?;
    Some((file, name, member_name(node)?))
}

fn listed_value<'s>(object: Node<'s>, name: &str) -> Option<Node<'s>> {
    let properties = if object.is("ObjectExpression") { object.nodes("properties") } else { Vec::new() };
    let last = properties.into_iter().rfind(|property| property.is("SpreadElement") || static_key(*property).as_deref() == Some(name))?;
    last.node("value").filter(|_| last.is("Property")).map(unwrapped).filter(|value| is_named(*value))
}

/// `tablePlace`: reads the table that `schema.users` names in the object `schema`.
pub fn listed_table(module: Module, node: Node, read: &mut dyn FnMut(Module, Node)) {
    let object = node.node("object").filter(|_| node.is("MemberExpression")).map(unwrapped);
    let Some((object, name)) = object.zip(member_name(node)) else { return };
    value_at(module, object, &mut |place, value| {
        if let Some(listed) = listed_value(unwrapped(value), &name) {
            read(place, listed);
        }
    });
}

fn listed_label(module: Module, node: Node) -> Option<String> {
    let mut label = None;
    listed_table(module, node, &mut |place, listed| label = Some(named_label(place, listed)));
    label
}

/// `declaredLabel`: the label of a table by its name, or by its place in an object that lists tables.
pub fn declared_label(module: Module, node: Node) -> String {
    let listed = match listing(module, node) {
        Some(listed) => LISTED.answer(listed, || listed_label(module, node)),
        None => listed_label(module, node),
    };
    listed.unwrap_or_else(|| named_label(module, node))
}

/// The place where a name is declared, which is one for all files and import names, or else its text.
fn named_label(module: Module, node: Node) -> String {
    let label = match imported_from(module, node) {
        Some((file, name)) => {
            let labels = FILES.answer(file.clone(), || file_labels(&file));
            labels.get(&name).cloned().or_else(|| LABELS.answer((file, name), || declared_at(module, node)))
        }
        None => Some(node).filter(|node| is_named(*node)).and_then(|node| declared_at(module, node)),
    };
    label.unwrap_or_else(|| module.scopes.source(node).to_string())
}

/// `tableLabel`: the alias of a table text, or the label of a table object.
pub fn table_label(module: Module, node: Option<Node>) -> Option<String> {
    let target = unwrapped(node?);
    if let Some(text) = string_value(Some(target)) {
        return Some(text.trim().rsplit(char::is_whitespace).next().unwrap_or_default().to_string());
    }
    is_named(target).then(|| declared_label(module, target))
}

/// `queriedNode`: the table a query names, before its alias or its text is read.
pub fn queried_node<'s>(steps: &[Step<'s>], root: Node<'s>) -> Option<Node<'s>> {
    match steps.iter().find(|step| named(step, &TABLE_STEPS)) {
        Some(step) => first_argument(step.call),
        None => first_argument(root).filter(|_| root.is("CallExpression")),
    }
}
