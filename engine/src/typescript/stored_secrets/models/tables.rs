//! Tables of Drizzle and models of Sequelize, both declared by a call with the columns as keys.
use super::{Column, Model, Relation};
use crate::typescript::stored_secrets::value::Library;
use crate::typescript::syntax::{Kind, Node, Stmt};

pub fn table(name: &str, library: Library, columns: Option<&Node>) -> Model {
    let mut model = Model::new(name, library);
    if let Some(Kind::Object(entries)) = columns.map(|node| &node.kind) {
        let names = entries.iter().filter_map(|entry| entry.key.clone());
        model.columns = names
            .map(|name| Column {
                name,
                ..Column::default()
            })
            .collect();
    }
    model
}

/// The names that `{ defaultScope: { attributes: { exclude: [...] } } }` leaves out of every query.
pub fn hide_by_default(model: &mut Model, options: Option<&Node>) {
    let path = ["defaultScope", "attributes", "exclude"];
    let found = path
        .iter()
        .try_fold(options, |node, key| match node.map(|node| &node.kind) {
            Some(Kind::Object(entries)) => Some(
                entries
                    .iter()
                    .find(|entry| entry.key.as_deref() == Some(key))
                    .map(|entry| &entry.value),
            ),
            _ => None,
        });
    let Some(Some(Node {
        kind: Kind::Array(items),
        ..
    })) = found
    else {
        return;
    };
    for item in items {
        if let Kind::Text(name) = &item.kind {
            model
                .columns
                .iter_mut()
                .filter(|column| column.name == *name)
                .for_each(|column| column.hidden = true);
        }
    }
}

/// What `relations(table, ({ one, many }) => ({ author: one(users) }))` of Drizzle declares.
pub fn relations(declaration: &Node) -> Vec<Relation> {
    let Kind::Function(function) = &declaration.kind else {
        return Vec::new();
    };
    let Some(Stmt::Return(Some(Node {
        kind: Kind::Object(entries),
        ..
    }))) = function.body.first()
    else {
        return Vec::new();
    };
    let each = entries.iter().filter_map(|entry| {
        let Kind::Call(callee, arguments) = &entry.value.kind else {
            return None;
        };
        let (
            Kind::Name(kind),
            Some(Node {
                kind: Kind::Name(target),
                ..
            }),
        ) = (&callee.kind, arguments.first())
        else {
            return None;
        };
        Some(Relation {
            field: entry.key.clone()?,
            target: target.clone(),
            many: kind == "many",
        })
    });
    each.collect()
}
