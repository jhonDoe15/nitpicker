//! What `new Schema({...})` declares.
use super::{Column, Model, Relation};
use crate::typescript::stored_secrets::value::Library;
use crate::typescript::syntax::{Entry, Function, Kind, Node, Pattern, Stmt};

fn entry<'a>(entries: &'a [Entry], key: &str) -> Option<&'a Node> {
    entries
        .iter()
        .find(|entry| entry.key.as_deref() == Some(key))
        .map(|entry| &entry.value)
}

fn reference(entries: &[Entry]) -> Option<String> {
    match &entry(entries, "ref")?.kind {
        Kind::Text(name) => Some(name.clone()),
        _ => None,
    }
}

fn off(node: &Node) -> bool {
    matches!(node.kind, Kind::Bool(false)) || matches!(node.kind, Kind::Number(value) if value == 0.0)
}

fn field(model: &mut Model, name: &str, node: &Node) {
    let (entries, many) = match &node.kind {
        Kind::Object(entries) => (Some(entries), false),
        Kind::Array(items) => match items.first().map(|item| &item.kind) {
            Some(Kind::Object(entries)) => (Some(entries), true),
            _ => (None, true),
        },
        _ => (None, false),
    };
    if let Some(target) = entries.and_then(|entries| reference(entries)) {
        model.relate(Relation {
            field: name.to_string(),
            target,
            many,
        });
        return;
    }
    let hidden = entries.is_some_and(|entries| entry(entries, "select").is_some_and(off));
    model.columns.push(Column {
        name: name.to_string(),
        hidden,
        excluded: false,
    });
}

/// One key of a definition; a spread may bring any column.
fn declared(model: &mut Model, entry: &Entry) {
    match &entry.key {
        Some(key) => field(model, key, &entry.value),
        None => model.opaque = true,
    }
}

/// The schema of a definition, under a name of its own until `model()` gives it one.
pub fn schema(name: &str, definition: Option<&Node>) -> Model {
    let mut model = Model::new(name, Library::Mongoose);
    match definition.map(|node| &node.kind) {
        Some(Kind::Object(entries)) => {
            for entry in entries {
                declared(&mut model, entry);
            }
        }
        _ => model.opaque = true,
    }
    model
}

fn emptied(node: &Node) -> bool {
    match &node.kind {
        Kind::Null => true,
        Kind::Text(text) => text.is_empty(),
        Kind::Name(name) => name == "undefined",
        _ => false,
    }
}

fn blank<'a>(node: &'a Node, document: &str) -> Option<&'a str> {
    let target = match &node.kind {
        Kind::Assign(target, "=", value) if emptied(value) => target,
        Kind::Delete(target) => target,
        _ => return None,
    };
    let Kind::Member(object, field) = &target.kind else {
        return None;
    };
    let held = match &object.kind {
        Kind::This => true,
        Kind::Name(name) => name == document,
        _ => false,
    };
    held.then_some(field.as_str())
}

/// The fields that a `post('save', hook)` empties in the document it is given, or in `this`.
pub fn blanked(hook: &Function) -> Vec<String> {
    let document = match hook.params.first().map(|param| &param.pattern) {
        Some(Pattern::Name(name)) => name.as_str(),
        _ => "",
    };
    let fields = hook.body.iter().filter_map(|statement| match statement {
        Stmt::Expr(node) => blank(node, document),
        _ => None,
    });
    fields.map(str::to_string).collect()
}
