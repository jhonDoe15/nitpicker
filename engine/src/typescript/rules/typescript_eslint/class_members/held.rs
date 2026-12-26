//! What a variable leads to when a class member is read through it.
use super::Side;
use super::receivers::annotation_of;
use super::usage::bare;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

/// What a variable that is neither `this` nor a class by its own name leads to.
#[derive(Clone)]
pub enum Held {
    This,
    Class(String, Side),
    Unknown,
}

/// The name of `Name` in a type annotation `: Name`, or of `typeof Name`, with the side of the class it stands for.
pub fn annotated_class(annotation: Node) -> Option<(String, Side)> {
    let (entity, side) = match annotation.kind() {
        "TSTypeReference" => (annotation.node("typeName")?, Side::Instance),
        "TSTypeQuery" => (annotation.node("exprName")?, Side::Static),
        _ => return None,
    };
    if entity.is("Identifier") {
        Some((entity.name()?.into_owned(), side))
    } else {
        None
    }
}

/// What the first definition of a variable says it holds: `const self = this` that nothing assigns again, or a name
/// with a type annotation.
pub fn held_by(names: &Scopes, variable: SymbolId) -> Held {
    let definitions = names.defs(variable);
    let Some(first) = definitions.first() else {
        return Held::Unknown;
    };
    if !first.node.is("VariableDeclarator") {
        let annotated = annotation_of(first.name).and_then(annotated_class);
        return annotated.map_or(Held::Unknown, |(name, side)| Held::Class(name, side));
    }
    let holds_this = first
        .node
        .node("init")
        .is_some_and(|init| bare(init).is("ThisExpression"));
    let declares = |name: Node| definitions.iter().any(|definition| definition.name == name);
    let assigned = || {
        names
            .references(variable)
            .iter()
            .any(|found| found.write && !declares(found.identifier))
    };
    if holds_this && !assigned() {
        Held::This
    } else {
        Held::Unknown
    }
}
