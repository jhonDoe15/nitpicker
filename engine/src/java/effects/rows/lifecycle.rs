//! `rows/Lifecycle.java`: whether a bulk update or delete would skip something the entity relies on: listeners,
//! auditing, versions, lifecycle callbacks, cascades, soft deletes or domain events.
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::ClassFile;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::program::Program;

const NAMESPACES: &[&str] = &["Ljakarta/persistence/", "Ljavax/persistence/"];
const FIELDS: &[&str] = &["Version"];
const METHODS: &[&str] = &["PreUpdate", "PostUpdate", "PreRemove", "PostRemove"];
const SPRING: &[&str] = &[
    "Lorg/springframework/data/annotation/LastModifiedDate;",
    "Lorg/springframework/data/annotation/LastModifiedBy;",
    "Lorg/springframework/data/annotation/Version;",
    "Lorg/springframework/data/domain/DomainEvents;",
];
const REMOVAL: &[&str] = &[
    "Lorg/hibernate/annotations/SQLDelete;",
    "Lorg/hibernate/annotations/SoftDelete;",
    "Lorg/hibernate/annotations/SQLUpdate;",
];
const COLLECTIONS: &[&str] = &["ElementCollection", "ManyToMany", "JoinTable", "CollectionTable"];
const AUDITED: &str = "Lorg/hibernate/envers/Audited;";
const AGGREGATE: &str = "org/springframework/data/domain/AbstractAggregateRoot";

fn named(member: &dyn Fn(&str) -> bool, names: &[&str]) -> bool {
    NAMESPACES
        .iter()
        .any(|namespace| names.iter().any(|name| member(&format!("{namespace}{name};"))))
}

fn has<T: Annotated>(member: &T) -> impl Fn(&str) -> bool + '_ {
    move |desc| member.annotation(desc).is_some()
}

fn cascades<T: Annotated>(member: &T) -> bool {
    let listed = |annotation: &Annotation| match annotations::value(Some(annotation), "cascade") {
        Some(Element::Array(values)) => !values.is_empty(),
        _ => false,
    };
    member.annotations().any(listed)
}

fn declares(node: &ClassFile, removal: bool) -> bool {
    if named(&has(node), &["EntityListeners"])
        || node.annotation(AUDITED).is_some()
        || (removal && node.any_annotation(REMOVAL).is_some())
    {
        return true;
    }
    let field = |field: &crate::java::bytecode::class::Field| {
        field.annotation(AUDITED).is_some()
            || (removal && named(&has(field), COLLECTIONS))
            || named(&has(field), FIELDS)
            || field.any_annotation(SPRING).is_some()
            || cascades(field)
    };
    let method = |method: &crate::java::bytecode::class::Method| {
        named(&has(method), METHODS) || method.any_annotation(SPRING).is_some() || cascades(method)
    };
    node.fields.iter().any(field) || node.methods.iter().any(method)
}

/// `Lifecycle.skipsBulk`.
pub fn skips_bulk(program: &Program, entity: &str, removal: bool) -> bool {
    let ancestors = program.index.ancestors(entity);
    for kind in std::iter::once(entity).chain(ancestors.order.iter().map(|name| &**name)) {
        let header = program.index.library(kind);
        if header
            .as_ref()
            .and_then(|header| header.class())
            .is_some_and(|node| declares(node, removal))
        {
            return true;
        }
    }
    program.index.is_subtype(entity, AGGREGATE)
}
