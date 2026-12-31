//! Entity classes of TypeORM and what `class-transformer` marks on them.
use super::{Column, Model, Relation};
use crate::typescript::stored_secrets::value::Library;
use crate::typescript::syntax::{Class, Kind, Node, Property, Stmt};

/// The name of a decorator, and what it is called with.
pub fn decorator(node: &Node) -> (&str, &[Node]) {
    match &node.kind {
        Kind::Name(name) => (name, &[]),
        Kind::Call(callee, arguments) => (callee.last_name(), arguments),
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

/// The relation that a decorator such as `@ManyToOne(() => User)` declares.
fn relation(field: &str, decorator_of: &Node) -> Option<Relation> {
    let (name, arguments) = decorator(decorator_of);
    if !matches!(name, "ManyToOne" | "OneToOne" | "OneToMany" | "ManyToMany") {
        return None;
    }
    Some(Relation {
        field: field.to_string(),
        target: arguments.first().and_then(target)?,
        many: name.ends_with("ToMany"),
    })
}

/// The column that a property with `@Column` or the like is.
fn column(property: &Property, all_excluded: bool) -> Option<Column> {
    let columns = property.decorators.iter().map(decorator);
    let columns = columns.filter(|(name, _)| name.ends_with("Column"));
    let hidden = columns
        .map(|(_, arguments)| says(arguments, "select", false))
        .next_back()?;
    let exposed = has(&property.decorators, "Expose");
    Some(Column {
        name: property.name.clone(),
        hidden,
        excluded: hides(&property.decorators) || (all_excluded && !exposed),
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
        for found in property
            .decorators
            .iter()
            .filter_map(|one| relation(&property.name, one))
        {
            model.relate(found);
        }
        model.columns.extend(column(property, all_excluded));
    }
    Some(model)
}
