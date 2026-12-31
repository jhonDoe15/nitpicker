//! Entity classes of TypeORM and what `class-transformer` marks on them.
use super::{Column, Model, Relation};
use crate::typescript::stored_secrets::value::Library;
use crate::typescript::syntax::{Class, Kind, Node, Stmt};

/// The name of a decorator, and what it is called with.
pub fn decorator(node: &Node) -> (&str, &[Node]) {
    match &node.kind {
        Kind::Name(name) => (name, &[]),
        Kind::Call(callee, arguments) => match &callee.kind {
            Kind::Name(name) => (name, arguments),
            Kind::Member(_, name) => (name, arguments),
            _ => ("", arguments),
        },
        _ => ("", &[]),
    }
}

pub fn has(decorators: &[Node], wanted: &str) -> bool {
    decorators.iter().any(|one| decorator(one).0 == wanted)
}

/// Whether `@Exclude()` or a `@Transform` keeps a property out of what is written.
pub fn hides(decorators: &[Node]) -> bool {
    decorators.iter().any(|one| match decorator(one) {
        ("Exclude", arguments) => !says(arguments, "toClassOnly", true),
        ("Transform", _) => true,
        _ => false,
    })
}

/// The class that `() => User` names.
fn target(node: &Node) -> Option<String> {
    let Kind::Function(function) = &node.kind else {
        return None;
    };
    match function.body.first() {
        Some(Stmt::Return(Some(Node {
            kind: Kind::Name(name), ..
        }))) => Some(name.clone()),
        _ => None,
    }
}

pub fn says(arguments: &[Node], key: &str, value: bool) -> bool {
    arguments.iter().any(|argument| match &argument.kind {
        Kind::Object(entries) => entries.iter().any(|entry| {
            entry.key.as_deref() == Some(key) && matches!(entry.value.kind, Kind::Bool(found) if found == value)
        }),
        _ => false,
    })
}

/// The model of a class with `@Entity`.
pub fn entity(class: &Class, decorators: &[Node]) -> Option<Model> {
    if !has(decorators, "Entity") {
        return None;
    }
    let mut model = Model::new(&class.name, Library::TypeOrm);
    let all_excluded = has(decorators, "Exclude");
    for property in &class.properties {
        let mut column = None;
        for one in &property.decorators {
            let (name, arguments) = decorator(one);
            match name {
                "ManyToOne" | "OneToOne" | "OneToMany" | "ManyToMany" => {
                    if let Some(target) = arguments.first().and_then(target) {
                        let many = name.ends_with("ToMany");
                        model.relations.push(Relation {
                            field: property.name.clone(),
                            target,
                            many,
                        });
                    }
                }
                _ if name.ends_with("Column") => column = Some(says(arguments, "select", false)),
                _ => {}
            }
        }
        if let Some(hidden) = column {
            let exposed = has(&property.decorators, "Expose");
            let excluded = hides(&property.decorators) || (all_excluded && !exposed);
            model.columns.push(Column {
                name: property.name.clone(),
                hidden,
                excluded,
            });
        }
    }
    Some(model)
}
