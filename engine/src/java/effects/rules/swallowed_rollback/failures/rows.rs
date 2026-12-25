//! Whether a repository keeps its entities with JPA, and whether a save writes its row at once: only the insert of a
//! new row with an identity column does, the rest waits for the flush. A row counts as new when the code makes it
//! and does not set its id, or hands it down from a method nothing in the project calls.
use super::callers::{Callers, Place};
use crate::java::bytecode::class::ClassFile;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ACONST_NULL, ARETURN, NEW, PUTFIELD};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{Program, is_abstract};
use crate::java::effects::stale::bulk::{ENTITY, ID};
use std::rc::Rc;

const JPA: &str = "org/springframework/data/jpa/repository/JpaRepository";
const GENERATED: &[&str] = &[
    "Ljakarta/persistence/GeneratedValue;",
    "Ljavax/persistence/GeneratedValue;",
];
/// Words in the name of a method that is handed a row that exists.
const UPDATES: &[&str] = &["update", "edit", "modify", "merge", "change", "patch"];
/// How many methods a value is followed through.
const DEPTH: usize = 4;

pub fn jpa(program: &Program, repository: &str, entity: Option<&str>) -> bool {
    let mapped = |entity: &str| {
        program
            .index
            .header(entity)
            .class()
            .is_some_and(|class| class.any_annotation(ENTITY).is_some())
    };
    program.index.is_subtype(repository, JPA) || entity.is_some_and(mapped)
}

/// Whether the entity, or a class it extends, has an id that the database gives on insert.
fn identity(program: &Program, entity: &str) -> bool {
    let ancestors = program.index.ancestors(entity);
    let lineage = std::iter::once(entity).chain(ancestors.order.iter().map(|kind| &**kind));
    let found = |class: &ClassFile| {
        let fields = class.fields.iter().filter(|field| field.any_annotation(ID).is_some());
        let methods = class
            .methods
            .iter()
            .filter(|method| method.any_annotation(ID).is_some());
        let values = fields.filter_map(|field| field.any_annotation(GENERATED));
        let mut values = values.chain(methods.filter_map(|method| method.any_annotation(GENERATED)));
        values.any(|value| annotations::enum_value(Some(value), "strategy") == Some("IDENTITY"))
    };
    lineage
        .filter_map(|kind| program.index.library(kind))
        .any(|header| header.class().is_some_and(found))
}

/// The fields of the entity, or of a class it extends, that hold its id.
fn ids(program: &Program, entity: &str) -> Vec<String> {
    let ancestors = program.index.ancestors(entity);
    let lineage = std::iter::once(entity).chain(ancestors.order.iter().map(|kind| &**kind));
    let mut found = Vec::new();
    for header in lineage.filter_map(|kind| program.index.library(kind)) {
        let Some(class) = header.class() else { continue };
        let fields = class.fields.iter().filter(|field| field.any_annotation(ID).is_some());
        found.extend(fields.map(|field| field.name.to_string()));
        let getters = class
            .methods
            .iter()
            .filter(|method| method.any_annotation(ID).is_some());
        found.extend(getters.map(|method| method.name.trim_start_matches("get").to_lowercase()));
    }
    found
}

/// Whether a setter is called on the parameter, as code does with a row it updates.
fn changed(flow: &MethodFlow, slot: u32) -> bool {
    let origins = Origins::new(flow);
    (0..flow.len()).any(|at| {
        flow.call(at).is_some_and(|call| call.name.starts_with("set"))
            && origins.identity(flow.receiver(at)).parameters.contains(slot)
    })
}

/// Whether the argument of the call is written as `null`.
fn null(flow: &MethodFlow, at: usize, position: usize) -> bool {
    let sources = flow.argument(at, position).unwrap_or_default();
    !sources.is_empty() && sources.iter().all(|source| flow.is(*source as usize, ACONST_NULL))
}

/// The position and class of the parameter in the slot.
fn parameter(flow: &MethodFlow, slot: u32) -> Option<(usize, Option<String>)> {
    let kinds = descriptor::arguments(&flow.def().desc);
    let at = (0..kinds.len()).find(|at| flow.parameter_slot(*at) == slot)?;
    Some((at, object_name(kinds[at]).map(String::from)))
}

/// What is known of the rows a method is handed: nothing for one the walk starts at, else the slots of those that
/// may exist already.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Given {
    called: bool,
    old: Vec<u32>,
}

pub struct Rows<'a> {
    program: &'a Program,
    pub callers: Rc<Callers<'a>>,
}

impl<'a> Rows<'a> {
    pub fn new(program: &'a Program, callers: Rc<Callers<'a>>) -> Rows<'a> {
        Rows { program, callers }
    }

    /// The class of the row when the value is one the code made, without an id of its own.
    fn made(&self, flow: &MethodFlow, at: usize) -> Option<String> {
        let kind = match flow.insn(at).map(|insn| (insn.opcode, &insn.operand)) {
            Some((NEW, Operand::Type(kind))) => kind.to_string(),
            _ => return None,
        };
        let ids = ids(self.program, &kind);
        let origins = Origins::new(flow);
        let own = |index: usize| origins.identity(flow.receiver(index)).terminals.contains(at as u32);
        let sets = |index: usize| {
            let Some(call) = flow.call(index).filter(|_| own(index)) else {
                return false;
            };
            let named = |id: &String| {
                let name = call.name.to_lowercase();
                name == format!("set{}", id.to_lowercase()) || name == id.to_lowercase()
            };
            (descriptor::argument_count(&call.desc) > 0 && ids.iter().any(named) && !null(flow, index, 0))
                || (&*call.name == "<init>" && self.writes(flow, index, call, &ids))
        };
        (!(0..flow.len()).any(sets)).then_some(kind)
    }

    /// Whether the constructor called at the node stores one of its arguments, other than `null`, in one of the fields.
    fn writes(&self, flow: &MethodFlow, at: usize, call: &Member, fields: &[String]) -> bool {
        let Some((owner, method)) = self.program.declaration(&call.owner, "<init>", &call.desc) else {
            return true;
        };
        let body = self.program.flow(&owner, method);
        let handed = |slot: &u32| parameter(&body, *slot).is_some_and(|(position, _)| !null(flow, at, position));
        let stores = |node: usize| {
            body.is(node, PUTFIELD)
                && body
                    .field(node)
                    .is_some_and(|field| fields.iter().any(|id| **id == *field.name))
                && body.operands(node).last().is_some_and(|value| {
                    Origins::new(&body)
                        .identity(Some(value))
                        .parameters
                        .items()
                        .iter()
                        .any(handed)
                })
        };
        (0..body.len()).any(stores)
    }

    /// The class of the row when the value can only be a new one.
    fn fresh(
        &self,
        flow: &Rc<MethodFlow>,
        value: Option<Sources<'_>>,
        given: &Given,
        depth: usize,
    ) -> Option<Option<String>> {
        let found = Origins::new(flow).identity(value);
        let mut entity = None;
        for source in found.terminals.items() {
            let source = *source as usize;
            if let Some(kind) = self.made(flow, source) {
                entity = Some(kind);
            } else if self.program.element(flow, source) {
                self.element(flow, source, given, depth)?;
            } else {
                entity = self.built(flow.call(source)?, depth)?;
            }
        }
        for slot in found.parameters.items() {
            let kind = self.handed(flow, *slot, given, depth)?;
            entity = entity.or(kind);
        }
        (!found.terminals.is_empty() || !found.parameters.is_empty()).then_some(entity)
    }

    /// The row a method of the project makes and gives back.
    fn built(&self, call: &Member, depth: usize) -> Option<Option<String>> {
        let (owner, method) = self.program.declaration(&call.owner, &call.name, &call.desc)?;
        if depth >= DEPTH || is_abstract(owner.method(method)) {
            return None;
        }
        let body = self.program.flow(&owner, method);
        let mut entity = None;
        for at in (0..body.len()).filter(|at| body.is(*at, ARETURN)) {
            entity = self.fresh(
                &body,
                body.top(at),
                &Given {
                    called: true,
                    old: Vec::new(),
                },
                depth + 1,
            )?;
        }
        entity.is_some().then_some(entity)
    }

    /// An element of a collection the method was handed.
    fn element(&self, flow: &Rc<MethodFlow>, at: usize, given: &Given, depth: usize) -> Option<()> {
        let mut value = flow.operands(at).first().copied();
        for _ in 0..6 {
            let found = Origins::new(flow).identity(value);
            if let ([], [slot]) = (found.terminals.items(), found.parameters.items()) {
                return self.handed(flow, *slot, given, depth).map(|_| ());
            }
            let [source] = found.terminals.items() else { return None };
            let walks = flow.calls_one_of(*source as usize, &["iterator", "next", "stream"]);
            value = flow.receiver(*source as usize).filter(|_| walks);
        }
        None
    }

    /// The class of the parameter in the slot, unless the row in it may exist already: the caller the walk came from
    /// hands on one like that, or every caller in the project does.
    fn handed(&self, flow: &Rc<MethodFlow>, slot: u32, given: &Given, depth: usize) -> Option<Option<String>> {
        let (position, kind) = parameter(flow, slot)?;
        let def = flow.def();
        let updates = UPDATES.iter().any(|word| def.name.to_lowercase().contains(word));
        let old = given.old.contains(&slot) || changed(flow, slot);
        if depth >= DEPTH || updates || old || def.name.contains("lambda$") {
            return None;
        }
        if given.called {
            return Some(kind);
        }
        let mut callers = self.callers.of(flow).peekable();
        let new = |(caller, at): &Place| {
            self.new_argument(caller, *at, position, kind.as_deref(), &Given::default(), depth + 1)
        };
        (callers.peek().is_none() || callers.any(new)).then_some(kind)
    }

    fn new_argument(
        &self,
        flow: &Rc<MethodFlow>,
        at: usize,
        position: usize,
        kind: Option<&str>,
        given: &Given,
        depth: usize,
    ) -> bool {
        let value = flow.argument(at, position);
        match kind.is_some_and(|kind| self.program.index.is_project(kind)) {
            true => self.fresh(flow, value, given, depth).is_some(),
            false => self.collection(flow, value, given, depth).is_some(),
        }
    }

    /// What the call at the node hands the body it runs.
    pub fn given(&self, flow: &Rc<MethodFlow>, at: usize, body: &MethodFlow, given: &Given) -> Given {
        let holds = |kind: &str| {
            let entity = || {
                self.program
                    .index
                    .node(kind)
                    .is_some_and(|one| one.class.any_annotation(ENTITY).is_some())
            };
            entity() || self.program.index.is_subtype(kind, "java/lang/Iterable")
        };
        let kinds = descriptor::arguments(&body.def().desc);
        let rows = kinds
            .iter()
            .enumerate()
            .filter_map(|(position, kind)| Some((position, object_name(kind)?)));
        let old = rows
            .filter(|(position, kind)| holds(kind) && !self.new_argument(flow, at, *position, Some(kind), given, 1));
        Given {
            called: true,
            old: old.map(|(position, _)| body.parameter_slot(position)).collect(),
        }
    }

    /// A collection handed on as it came.
    fn collection(&self, flow: &Rc<MethodFlow>, value: Option<Sources<'_>>, given: &Given, depth: usize) -> Option<()> {
        let found = Origins::new(flow).identity(value);
        let [slot] = found.parameters.items() else { return None };
        found
            .terminals
            .is_empty()
            .then(|| self.handed(flow, *slot, given, depth))?
            .map(|_| ())
    }

    pub fn inserts_now(&self, flow: &Rc<MethodFlow>, at: usize, entity: Option<&str>, given: &Given) -> bool {
        let known = |kind: &str| identity(self.program, kind);
        if entity.is_some_and(|entity| !known(entity)) {
            return false;
        }
        let argument = flow.argument(at, 0);
        let several = flow
            .call(at)
            .is_some_and(|call| call.desc.starts_with("(Ljava/lang/Iterable;"));
        if several {
            return self.collection(flow, argument, given, 0).is_some() && entity.is_some_and(known);
        }
        let Some(made) = self.fresh(flow, argument, given, 0) else {
            return false;
        };
        entity.or(made.as_deref()).is_some_and(known)
    }
}
