//! What `new Schema({...})` declares.
use super::{Column, Model, Relation};
use crate::typescript::stored_secrets::value::Library;
use crate::typescript::syntax::{Entry, Kind, Node};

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
        model.relations.push(Relation {
            field: name.to_string(),
            target,
            many,
        });
        return;
    }
    let hidden = entries
        .is_some_and(|entries| entry(entries, "select").is_some_and(|node| matches!(node.kind, Kind::Bool(false))));
    model.columns.push(Column {
        name: name.to_string(),
        hidden,
        excluded: false,
    });
}

/// The schema of a definition, under a name of its own until `model()` gives it one.
pub fn schema(name: &str, definition: Option<&Node>) -> Model {
    let mut model = Model::new(name, Library::Mongoose);
    match definition.map(|node| &node.kind) {
        Some(Kind::Object(entries)) => {
            for entry in entries {
                match &entry.key {
                    Some(key) => field(&mut model, key, &entry.value),
                    None => model.opaque = true,
                }
            }
        }
        _ => model.opaque = true,
    }
    model
}
