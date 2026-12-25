//! The rows a method adds: a save of a JPA entity that the method made itself, so that no other transaction can see
//! it before the commit. An id that comes from elsewhere may name a row that exists, so such a save is left out. A
//! save of a row that is found or else made adds one whenever none was found, so it counts.
use super::makes::{Made, Object};
use super::values::{Bound, Given, Row, Tracer};
use crate::java::bytecode::class::ClassFile;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries::Call;
use crate::java::effects::races::repositories::Repositories;
use crate::java::effects::scopes::{TRANSACTIONAL, annotated};
use crate::java::effects::stale::bulk::{ENTITY, ID};
use std::rc::Rc;

const SAVES: &[&str] = &["save", "saveAndFlush", "persist", "persistAndFlush"];
const MANAGERS: &[&str] = &["jakarta/persistence/EntityManager", "javax/persistence/EntityManager"];
const BEFORE_INSERT: &[&str] = &["Ljakarta/persistence/PrePersist;", "Ljavax/persistence/PrePersist;"];
/// Parts of the annotation names that give an id its value on insert.
const GENERATORS: &[&str] = &["Generat", "Uuid", "Tsid", "Snowflake", "Ulid"];

pub fn manager(program: &Program, owner: &str) -> bool {
    program.index.is_subtype_of_any(owner, MANAGERS)
}

/// Whether the method runs in a transaction of its own, which commits when it returns.
fn apart(program: &Program, target: &Member) -> bool {
    let Some((owner, method)) = program.declaration(&target.owner, &target.name, &target.desc) else {
        return false;
    };
    let annotation = annotated(&owner.class, owner.method(method), TRANSACTIONAL);
    ["propagation", "value"]
        .iter()
        .any(|name| annotations::enum_value(annotation, name) == Some("REQUIRES_NEW"))
}

/// Whether the call may add a row: a save of a Spring Data repository or an `EntityManager`.
pub fn saves(program: &Program, call: &Call) -> bool {
    let target = &call.target;
    let known = program.kinds.is_repository(&target.owner) || manager(program, &target.owner);
    let saving = known && SAVES.contains(&&*target.name) && call.flow.call(call.index).is_some();
    saving && !apart(program, target)
}

/// The names of the id of an entity, and whether the entity or its mapping gives it a value on insert.
fn identifiers(program: &Program, entity: &str) -> (Vec<String>, bool) {
    let ancestors = program.index.ancestors(entity);
    let lineage = std::iter::once(entity).chain(ancestors.order.iter().map(|kind| &**kind));
    let (mut names, mut generated) = (Vec::new(), false);
    let gives = |member: &dyn Fn() -> Vec<String>| {
        member()
            .iter()
            .any(|desc| GENERATORS.iter().any(|part| desc.contains(part)))
    };
    let mut read = |class: &ClassFile| {
        for field in class.fields.iter().filter(|field| field.any_annotation(ID).is_some()) {
            names.push(field.name.to_string());
            generated |= gives(&|| {
                field
                    .annotations()
                    .map(|annotation| annotation.desc.to_string())
                    .collect()
            });
        }
        for method in &class.methods {
            if method.any_annotation(ID).is_some() {
                let property = method.name.strip_prefix("get").unwrap_or(&method.name);
                let mut letters = property.chars();
                names.extend(
                    letters
                        .next()
                        .map(|first| first.to_lowercase().chain(letters).collect::<String>()),
                );
                generated |= gives(&|| {
                    method
                        .annotations()
                        .map(|annotation| annotation.desc.to_string())
                        .collect()
                });
            }
            generated |= method.any_annotation(BEFORE_INSERT).is_some();
        }
    };
    for kind in lineage {
        if let Some(header) = program.index.library(kind) {
            header.class().into_iter().for_each(&mut read);
        }
    }
    (names, generated)
}

/// The id the code gave the new object: `Some(None)` when the insert gives it one, `None` when it may be the id of
/// a row that exists.
fn id_of(object: &Object, names: &[String], generated: bool) -> Option<Option<(usize, u32)>> {
    let [name] = names else { return None };
    match object.field(name)? {
        Given::Fresh(flow, node) => Some(Some((flow, node))),
        Given::Nothing if generated => Some(None),
        _ => None,
    }
}

/// The row a save adds when it saves a new object, `None` when nothing shows that it ever does.
pub fn added(program: &Program, repositories: &Repositories<'_>, save: &Call) -> Option<Row> {
    let (flow, index) = (&save.flow, save.index);
    let (tracer, at) = (Tracer::new(program), Bound::plain(flow));
    let identity = Origins::new(flow).identity(flow.argument(index, 0));
    let mut nodes = identity.terminals.items().to_vec();
    let made = Made::new(&tracer, &at, 0);
    let kept = |entity: &str| match repositories.receiver(flow, index) {
        Some(repository) => repositories
            .entity(&repository)
            .is_some_and(|kind| program.index.is_subtype(entity, &kind)),
        None => true,
    };
    let mapped = |entity: &str| {
        program
            .index
            .header(entity)
            .class()
            .is_some_and(|class| class.any_annotation(ENTITY).is_some())
    };
    let new = |object: &Rc<Object>| {
        let entity = &object.class;
        if !mapped(entity) || !kept(entity) {
            return None;
        }
        let (ids, generated) = identifiers(program, entity);
        let id = id_of(object, &ids, generated)?;
        Some((entity.clone(), ids, id))
    };
    let rows: Vec<_> = nodes
        .iter()
        .map(|node| made.given(*node).and_then(|object| new(&object)))
        .collect();
    let falls_back = nodes.iter().any(|node| made.falls_back(*node));
    let maybe = falls_back || !identity.parameters.is_empty() || rows.iter().any(Option::is_none);
    let (entity, ids, id) = rows.into_iter().flatten().next()?;
    nodes.push(index as u32);
    Some(Row {
        flow: flow.id,
        nodes,
        entity,
        ids,
        id,
        maybe,
    })
}
