//! What a method does with a loaded entity: the fields it reads and writes, whether it hands the entity back, and
//! whether the entity goes where this cannot be seen. Project methods the entity is passed to are followed.
mod seen;

use super::bulk::ENTITY;
use super::keys;
use crate::java::bytecode::class::{ACC_ENUM, ACC_STATIC};
use crate::java::bytecode::code::opcodes::{
    ARETURN, ASTORE, CHECKCAST, DUP, GETFIELD, IFNONNULL, IFNULL, INSTANCEOF, INVOKESTATIC, MONITORENTER, MONITOREXIT,
    NOP, POP, PUTFIELD,
};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::index::ACC_ABSTRACT;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins;
use crate::java::effects::flow::program::Program;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use seen::Given;
pub use seen::{Fields, Seen};

const DEPTH: usize = 4;
const PASSED_ON: &[&str] = &["requireNonNull", "requireNonNullElse", "of", "ofNullable"];
/// Library calls that may set any field of an object they are given, or read its row again.
const REWRITES: &[&str] = &[
    "copyProperties",
    "map",
    "updateValue",
    "refresh",
    "detach",
    "evict",
    "merge",
    "populate",
];
const PERSISTENCE: &[&str] = &["jakarta/persistence/", "javax/persistence/", "org/hibernate/"];
/// Calls on a repository or an entity manager that take the entity for its row, not for its values.
const ROW_ONLY: &[&str] = &["delete", "remove", "contains", "setParameter"];

/// Where the followed entity comes from in a method.
#[derive(Debug, Clone, Copy)]
pub enum Start {
    Made(usize),
    Parameter(u32),
}

/// The method body a call runs, when only one can.
pub fn target(program: &Program, call: &Member) -> Option<Rc<MethodFlow>> {
    let (owner, method) = program.declaration(&call.owner, &call.name, &call.desc)?;
    let below = program.index.implementations(&owner.class.name);
    let declared = |class: &str| program.declaration(class, &call.name, &call.desc);
    let (owner, method) = if owner.method(method).access & ACC_ABSTRACT == 0 {
        (owner, method)
    } else {
        declared(&below.first()?.class.name)?
    };
    let one =
        |class: &str| declared(class).is_some_and(|(found, at)| found.class.name == owner.class.name && at == method);
    if owner.method(method).access & ACC_ABSTRACT != 0 || !below.iter().all(|loaded| one(&loaded.class.name)) {
        return None;
    }
    program.body(&owner, method).filter(|flow| flow.analyzed())
}

/// The instructions that take the value an instruction makes, with the operand it is.
type Consumers = HashMap<u32, Vec<(usize, usize)>>;

fn consumers(flow: &MethodFlow) -> Consumers {
    let mut found = Consumers::new();
    for index in 0..flow.len() {
        for (position, operand) in flow.operands(index).iter().enumerate() {
            operand
                .iter()
                .for_each(|source| found.entry(*source).or_default().push((index, position)));
        }
        if origins::is_load(flow, index) {
            for store in flow.local(index).unwrap_or_default() {
                found.entry(*store).or_default().push((index, 0));
            }
        }
    }
    found
}

pub struct Follower<'a> {
    program: &'a Program,
    consumers: RefCell<HashMap<usize, Rc<Consumers>>>,
}

impl<'a> Follower<'a> {
    pub fn new(program: &'a Program) -> Follower<'a> {
        Follower {
            program,
            consumers: RefCell::default(),
        }
    }

    pub fn follow(&self, flow: &MethodFlow, start: Start) -> Seen {
        self.within(flow, start, 0)
    }

    fn consumers(&self, flow: &MethodFlow) -> Rc<Consumers> {
        self.consumers
            .borrow_mut()
            .entry(flow.id)
            .or_insert_with(|| Rc::new(consumers(flow)))
            .clone()
    }

    fn within(&self, flow: &MethodFlow, start: Start, depth: usize) -> Seen {
        if depth > DEPTH || !flow.analyzed() {
            return Seen::unknown();
        }
        let consumers = self.consumers(flow);
        let mut open = started(flow, start);
        let mut aliases = HashSet::new();
        let mut copies: HashMap<u32, Fields> = HashMap::new();
        let mut seen = Seen::default();
        while let Some(alias) = open.pop() {
            if !aliases.insert(alias) {
                continue;
            }
            for (user, position) in consumers.get(&alias).map_or(&[][..], Vec::as_slice) {
                match self.used(flow, *user, *position, depth, &mut seen) {
                    Given::Nothing => {}
                    Given::Same => open.push(*user as u32),
                    Given::Copy(fields) => {
                        for site in made_at(flow, *user) {
                            copies.entry(site).or_default().extend(fields.iter().cloned());
                        }
                    }
                }
            }
        }
        for (site, fields) in &copies {
            seen.through(fields, &self.within(flow, Start::Made(*site as usize), depth + 1));
        }
        seen
    }

    /// Takes in one use of the entity.
    fn used(&self, flow: &MethodFlow, user: usize, position: usize, depth: usize, seen: &mut Seen) -> Given {
        let field = || flow.field(user).map(|field| field.name.to_string());
        match flow.insn(user).map_or(NOP, |insn| insn.opcode) {
            CHECKCAST | DUP | ASTORE => return Given::Same,
            _ if origins::is_load(flow, user) => return Given::Same,
            IFNULL | IFNONNULL | INSTANCEOF | MONITORENTER | MONITOREXIT | POP => {}
            ARETURN => seen.returned = true,
            GETFIELD => seen.reads.extend(field()),
            PUTFIELD if position == 0 => seen.writes.extend(field()),
            PUTFIELD if flow.field(user).is_some_and(|field| self.entity(&field.owner)) => {}
            _ if flow.dynamic(user).is_some() => self.captured(flow, user, position, depth, seen),
            _ => match flow.call(user).cloned() {
                Some(call) => return self.called(flow, user, &call, position, depth, seen),
                None => seen.escapes = true,
            },
        }
        Given::Nothing
    }

    /// An entity in a field of another entity is a reference to its row.
    fn entity(&self, name: &str) -> bool {
        self.program
            .index
            .node(name)
            .is_some_and(|node| node.class.any_annotation(ENTITY).is_some())
    }

    fn captured(&self, flow: &MethodFlow, user: usize, position: usize, depth: usize, seen: &mut Seen) {
        let uses = self.program.lambdas(flow);
        let made = uses.iter().find(|made| made.index == user);
        match made.map(|made| &made.bodies[..]) {
            Some([body]) => {
                let inner = self.within(body, Start::Parameter(slot(body, position)), depth + 1);
                seen.add(&inner);
                seen.escapes |= inner.returned;
                seen.reads.extend(inner.carries);
            }
            _ => seen.escapes = true,
        }
    }

    fn called(
        &self,
        flow: &MethodFlow,
        user: usize,
        call: &Member,
        position: usize,
        depth: usize,
        seen: &mut Seen,
    ) -> Given {
        if &*call.owner == "java/util/Optional" {
            return self.optional(flow, user, &call.name, position, depth, seen);
        }
        if call.owner.starts_with("kotlin/jvm/internal/") || position == 0 && &*call.name == "<init>" {
            return Given::Nothing;
        }
        if &*call.owner == "java/util/Objects" && PASSED_ON.contains(&&*call.name) {
            return Given::Same;
        }
        self.passed(call, position, flow.is(user, INVOKESTATIC), depth, seen)
    }

    /// The entity as operand `position` of a call.
    fn passed(&self, call: &Member, position: usize, fixed: bool, depth: usize, seen: &mut Seen) -> Given {
        if let Some(body) = target(self.program, call) {
            let inner = self.within(&body, Start::Parameter(slot(&body, position)), depth + 1);
            if position == 0 && keys::accessor(self.program, call) {
                seen.add(&inner);
                return Given::Nothing;
            }
            return self.answered(&call.desc, &call.name, inner, seen);
        }
        let name = &&*call.name;
        let repository = self.program.kinds.is_repository(&call.owner);
        if repository && matches!(*name, "save" | "saveAndFlush") {
            return Given::Same;
        }
        let row = position > 0 && ROW_ONLY.contains(name);
        if !(row && (repository || PERSISTENCE.iter().any(|package| call.owner.starts_with(package)))) {
            seen.escapes = true;
            seen.rewritten |= (position > 0 || fixed) && REWRITES.contains(name);
        }
        Given::Nothing
    }

    /// Takes in what a project method did with the entity. An object of the project that the method makes from it
    /// stands for the fields the method read.
    fn answered(&self, desc: &str, name: &str, mut inner: Seen, seen: &mut Seen) -> Given {
        let index = &self.program.index;
        let object = |name: &str| {
            index.is_project(name) && index.node(name).is_some_and(|node| node.class.access & ACC_ENUM == 0)
        };
        let mut fields = std::mem::take(&mut inner.carries);
        if name == "<init>" || descriptor::object_name(descriptor::returns(desc)).is_some_and(object) {
            fields.extend(std::mem::take(&mut inner.reads));
        }
        seen.add(&inner);
        match (inner.returned, fields.is_empty()) {
            (true, _) => Given::Same,
            (false, true) => Given::Nothing,
            (false, false) => Given::Copy(fields),
        }
    }

    fn optional(
        &self,
        flow: &MethodFlow,
        user: usize,
        name: &str,
        position: usize,
        depth: usize,
        seen: &mut Seen,
    ) -> Given {
        if keys::unwraps(flow, user) || matches!(name, "of" | "ofNullable" | "filter") && position == 0 {
            self.mapped(flow, user, depth, seen);
            return Given::Same;
        }
        if matches!(name, "isPresent" | "isEmpty") || position > 0 {
            return Given::Nothing;
        }
        match self.mapped(flow, user, depth, seen) {
            None => {
                seen.escapes = true;
                Given::Nothing
            }
            Some(_) if matches!(name, "ifPresent" | "ifPresentOrElse") => Given::Nothing,
            Some(given) => given,
        }
    }

    /// Takes in what the function handed to an `Optional` call does with the entity; `None` when it is not known.
    fn mapped(&self, flow: &MethodFlow, user: usize, depth: usize, seen: &mut Seen) -> Option<Given> {
        let uses = self.program.lambdas(flow);
        let made = uses
            .iter()
            .find(|made| made.consumer == Some(user) && made.argument == 0)?;
        if let Some(target) = &made.reference {
            let takes = descriptor::argument_count(&target.desc);
            let last = self.program.declaration(&target.owner, &target.name, &target.desc);
            let fixed = last.is_some_and(|(owner, method)| owner.method(method).access & ACC_STATIC != 0);
            let position = if fixed { takes.saturating_sub(1) } else { takes };
            return Some(self.passed(target, position, fixed, depth, seen));
        }
        let [body] = &made.bodies[..] else { return None };
        let element = descriptor::argument_count(&body.def().desc).saturating_sub(1);
        let inner = self.within(body, Start::Parameter(body.parameter_slot(element)), depth + 1);
        Some(self.answered(&body.def().desc, &body.def().name, inner, seen))
    }
}

/// The values the entity is at the start.
fn started(flow: &MethodFlow, start: Start) -> Vec<u32> {
    match start {
        Start::Made(index) => vec![index as u32],
        Start::Parameter(slot) => {
            let own = |index: &usize| {
                origins::is_load(flow, *index)
                    && flow.var(*index) == Some(slot)
                    && flow.local(*index).is_some_and(<[u32]>::is_empty)
            };
            (0..flow.len()).filter(own).map(|index| index as u32).collect()
        }
    }
}

/// The values that hold the object a call makes: the new object of a constructor, or the answer.
fn made_at(flow: &MethodFlow, user: usize) -> Vec<u32> {
    let constructor = flow.call(user).is_some_and(|call| &*call.name == "<init>");
    if constructor {
        flow.operands(user).first().copied().unwrap_or_default().to_vec()
    } else {
        vec![user as u32]
    }
}

/// The parameter slot that holds operand `position` of a call to the method (or a value a lambda captured), the
/// receiver first.
pub fn slot(body: &MethodFlow, position: usize) -> u32 {
    if body.def().access & ACC_STATIC != 0 {
        return body.parameter_slot(position);
    }
    if position == 0 {
        0
    } else {
        body.parameter_slot(position - 1)
    }
}
