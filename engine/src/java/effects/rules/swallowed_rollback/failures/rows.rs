//! Whether a repository keeps its entities with JPA, and whether a save writes its row at once: only the insert of a
//! new row with an identity column does, the rest waits for the flush.
use crate::java::bytecode::class::ClassFile;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::NEW;
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::stale::bulk::{ENTITY, ID};

const JPA: &str = "org/springframework/data/jpa/repository/JpaRepository";
const GENERATED: &[&str] = &["Ljakarta/persistence/GeneratedValue;", "Ljavax/persistence/GeneratedValue;"];
/// How a method that makes a new object is often named.
const FACTORIES: &[&str] = &["to", "build", "create", "new", "map", "from", "of"];
/// Reads that hand out a loaded row.
const LOADS: &[&str] = &["find", "get", "read", "query", "search", "load"];

pub fn jpa(program: &Program, repository: &str, entity: Option<&str>) -> bool {
    let mapped =
        |entity: &str| program.index.header(entity).class().is_some_and(|class| class.any_annotation(ENTITY).is_some());
    program.index.is_subtype(repository, JPA) || entity.is_some_and(mapped)
}

/// Whether the entity, or a class it extends, has an id that the database gives on insert.
fn identity(program: &Program, entity: &str) -> bool {
    let ancestors = program.index.ancestors(entity);
    let lineage = std::iter::once(entity).chain(ancestors.order.iter().map(|kind| &**kind));
    let found = |class: &ClassFile| {
        let fields = class.fields.iter().filter(|field| field.any_annotation(ID).is_some());
        let methods = class.methods.iter().filter(|method| method.any_annotation(ID).is_some());
        let values = fields.filter_map(|field| field.any_annotation(GENERATED));
        let mut values = values.chain(methods.filter_map(|method| method.any_annotation(GENERATED)));
        values.any(|value| annotations::enum_value(Some(value), "strategy") == Some("IDENTITY"))
    };
    lineage.filter_map(|kind| program.index.library(kind)).any(|header| header.class().is_some_and(found))
}

/// Whether the value saved can be a row that was read before.
fn loaded(program: &Program, flow: &MethodFlow, value: &[u32]) -> bool {
    let read = |at: usize| {
        flow.call(at).is_some_and(|call| {
            let store = program.kinds.is_repository(&call.owner) || call.owner.ends_with("/persistence/EntityManager");
            store && LOADS.iter().any(|prefix| call.name.starts_with(prefix))
        })
    };
    Origins::new(flow).depends_on(Some(value), read)
}

/// Whether a setter is called on the parameter, as code does with a row it updates.
fn changed(flow: &MethodFlow, slot: u32) -> bool {
    let origins = Origins::new(flow);
    (0..flow.len()).any(|at| {
        flow.call(at).is_some_and(|call| call.name.starts_with("set"))
            && origins.identity(flow.receiver(at)).parameters.contains(slot)
    })
}

/// The class of the parameter in the slot.
fn parameter(flow: &MethodFlow, slot: u32) -> Option<String> {
    let kinds = descriptor::arguments(&flow.def().desc);
    let at = (0..kinds.len()).find(|at| flow.parameter_slot(*at) == slot)?;
    object_name(kinds[at]).map(String::from)
}

pub fn inserts_now(program: &Program, flow: &MethodFlow, at: usize, entity: Option<&str>) -> bool {
    let Some(value) = flow.argument(at, 0) else { return false };
    if loaded(program, flow, value) {
        return false;
    }
    let found = Origins::new(flow).identity(Some(value));
    let mut entity = entity.map(String::from);
    let mut new = false;
    for source in found.terminals.items() {
        let source = *source as usize;
        if let Some(Operand::Type(kind)) = flow.insn(source).filter(|_| flow.is(source, NEW)).map(|i| &i.operand) {
            entity = Some(kind.to_string());
            new = true;
        } else if program.element(flow, source) {
            new = true;
        } else if let Some(call) = flow.call(source) {
            new |= FACTORIES.iter().any(|prefix| call.name.starts_with(prefix));
        }
    }
    for slot in found.parameters.items() {
        if !changed(flow, *slot) {
            new = true;
            entity = entity.or_else(|| parameter(flow, *slot));
        }
    }
    new && entity.is_some_and(|entity| identity(program, &entity))
}
