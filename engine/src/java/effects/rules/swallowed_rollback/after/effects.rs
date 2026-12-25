//! What a failure leaves behind: what its handler stores and changes, and what is left undone because the rest of
//! the `try` did not run.
use super::super::failures::exceptions;
use super::values::{Locals, onward};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::*;
use crate::java::bytecode::code::{Operand, TryCatch};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_BRIDGE;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::{self, Origins};
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::reach;
use std::collections::HashSet;

/// The first word of the names of methods that only read.
const READS: &[&str] =
    &["get", "is", "has", "size", "contains", "equals", "hashCode", "toString", "to", "find", "load"];
/// Libraries that only write a log or a metric.
const LOGS: &[&str] = &[
    "org/slf4j/",
    "java/util/logging/",
    "java/lang/System$Logger",
    "java/io/PrintStream",
    "org/apache/logging/",
    "org/apache/log4j/",
    "org/apache/commons/logging/",
    "org/jboss/logging/",
    "ch/qos/logback/",
    "com/google/common/flogger/",
    "io/github/oshai/kotlinlogging/",
    "mu/",
    "io/micrometer/",
    "io/opentelemetry/",
    "io/prometheus/",
    "com/codahale/metrics/",
];
/// Values nothing can be changed in.
const FIXED: &[&str] = &["java/lang/", "java/math/", "java/time/", "java/util/UUID", "java/util/Optional"];

/// An object as two places of a method see it.
#[derive(PartialEq, Eq, Hash, Clone)]
pub enum Key {
    Node(u32),
    Parameter(u32),
    Field(String),
}

pub fn keys(flow: &MethodFlow, value: Option<Sources<'_>>) -> Vec<Key> {
    let identity = Origins::new(flow).identity(value);
    let node = |at: &u32| match flow.field(*at as usize) {
        Some(field) => Key::Field(field.name.to_string()),
        None => Key::Node(*at),
    };
    let parameters = identity.parameters.items().iter().map(|slot| Key::Parameter(*slot));
    identity.terminals.items().iter().map(node).chain(parameters).collect()
}

/// Objects that show the failure. `fields` are those in fields that a call was made on, which may be services: only
/// a condition on them counts.
#[derive(Default, Clone)]
pub struct Changed {
    pub keys: HashSet<Key>,
    pub fields: HashSet<Key>,
}

impl Changed {
    /// The fields among them, by name. An object sees those of its own in all its methods.
    pub fn of_the_object(&self) -> Changed {
        let named = |keys: &HashSet<Key>| keys.iter().filter(|key| matches!(key, Key::Field(_))).cloned().collect();
        Changed { keys: named(&self.keys), fields: named(&self.fields) }
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.fields.is_empty()
    }
}

#[derive(Default)]
pub struct Effects {
    /// The nodes whose values exist because of the failure.
    nodes: Vec<bool>,
    /// The nodes that did not run because of it.
    skipped: Vec<bool>,
    pub changed: Changed,
    undone: HashSet<Key>,
    /// The objects the handler puts the exception into.
    told: HashSet<Key>,
}

/// Whether the name begins with one of the words that stand for a read: `isOpen` does, `issue` does not.
fn reads(name: &str) -> bool {
    let word = |rest: &str| !rest.starts_with(|next: char| next.is_ascii_lowercase());
    name == "<init>" || READS.iter().any(|read| name.strip_prefix(read).is_some_and(word))
}

/// Whether the call can keep what it is given, as `errors.add(e)` and `first.addSuppressed(e)` do.
fn keeps(call: &Member) -> bool {
    call.owner.starts_with("java/util/") || &*call.name == "addSuppressed"
}

fn logs(class: &str) -> bool {
    LOGS.iter().any(|library| class.starts_with(library))
}

/// The collections and exceptions, those in fields left out, that the nodes put an exception into.
fn told(program: &Program, flow: &MethodFlow, nodes: &[bool]) -> HashSet<Key> {
    let calls = (0..flow.len()).filter(|at| nodes[*at] && flow.call(*at).is_some_and(|call| keeps(call)));
    let telling = calls.filter(|at| flow.operands(*at).iter().any(|one| exceptions::is_one(program, flow, Some(one))));
    let taken = |at: usize| flow.operands(at).iter().flat_map(|one| keys(flow, Some(one))).collect::<Vec<_>>();
    telling.flat_map(taken).filter(|key| matches!(key, Key::Node(_) | Key::Parameter(1..))).collect()
}

fn blocks(flow: &MethodFlow) -> &[TryCatch] {
    flow.def().code.as_ref().map_or(&[], |code| &code.try_catch[..])
}

/// The nodes that run after `start`, in the same round of a loop.
fn round(flow: &MethodFlow, start: usize) -> Vec<bool> {
    let mut found = vec![false; flow.len()];
    let mut stack = vec![start];
    while let Some(at) = stack.pop() {
        if at < flow.len() && !std::mem::replace(&mut found[at], true) {
            stack.extend(onward(flow, at).into_iter().filter(|to| *to > at));
        }
    }
    found
}

/// Whether the node counts the rounds of a loop around it, which the loop tests whether anything failed or not.
fn steps_loop(flow: &MethodFlow, at: usize) -> bool {
    let Some(Operand::Iinc { var, .. }) = flow.insn(at).map(|insn| &insn.operand) else { return false };
    let mut back = (at..flow.len()).filter_map(|from| flow.jump(from).filter(|to| *to <= at).map(|to| (to, from)));
    back.any(|(head, end)| {
        let test = (head..end).find(|node| flow.jump(*node).is_some_and(|_| !flow.is(*node, GOTO)));
        test.is_some_and(|test| (head..test).any(|node| flow.var(node) == Some(u32::from(*var))))
    })
}

/// The fields that a method of the same object stores to.
fn own_stores(program: &Program, flow: &MethodFlow, at: usize) -> Vec<String> {
    let Some(call) = flow.call(at) else { return Vec::new() };
    let found = program.declaration(&call.owner, &call.name, &call.desc);
    let Some((owner, method)) = found.filter(|(owner, method)| owner.method(*method).access & ACC_BRIDGE == 0) else {
        return Vec::new();
    };
    let body = program.flow(&owner, method);
    let stores = (0..body.len()).filter(|at| body.is(*at, PUTFIELD) || body.is(*at, PUTSTATIC));
    stores.filter_map(|at| body.field(at).map(|field| field.name.to_string())).collect()
}

/// The objects the nodes change: by a store to a field or an array, or by a call on them or with them.
fn changes(program: &Program, flow: &MethodFlow, nodes: &[bool]) -> Changed {
    let mut found = Changed::default();
    let instance = flow.def().access & ACC_STATIC == 0;
    let this = |key: &Key| instance && *key == Key::Parameter(0);
    for at in (0..flow.len()).filter(|at| nodes[*at]) {
        if let Some(field) = flow.field(at).filter(|_| flow.is(at, PUTFIELD) || flow.is(at, PUTSTATIC)) {
            found.keys.insert(Key::Field(field.name.to_string()));
        }
        let operands = flow.operands(at);
        if flow.is(at, PUTFIELD) || (i32::from(IASTORE)..=i32::from(SASTORE)).contains(&flow.opcode(at)) {
            let target = keys(flow, operands.first().copied());
            found.keys.extend(target.into_iter().filter(|key| !this(key)));
        }
        let Some(call) = flow.call(at) else { continue };
        if reads(&call.name) || logs(&call.owner) {
            continue;
        }
        let receiver = usize::from(!flow.is(at, INVOKESTATIC));
        let kinds = descriptor::arguments(&call.desc);
        for (position, operand) in operands.iter().enumerate() {
            let kind = position.checked_sub(receiver).and_then(|argument| kinds.get(argument).copied());
            let class = kind.map_or(Some(&*call.owner), descriptor::object_name);
            let fixed = |class: &str| !class.contains("StringBu") && FIXED.iter().any(|one| class.starts_with(one));
            if class.is_none_or(fixed) {
                continue;
            }
            for key in keys(flow, Some(operand)) {
                match key {
                    key if this(&key) => {
                        let stores = own_stores(program, flow, at);
                        found.keys.extend(stores.into_iter().map(Key::Field));
                    }
                    Key::Field(_) => {
                        found.fields.insert(key);
                    }
                    key => {
                        found.keys.insert(key);
                    }
                }
            }
        }
    }
    found
}

impl Effects {
    /// What only runs once the handler at the node has taken a failure of the call at `at`, and what that changes.
    pub fn of_handler(program: &Program, flow: &MethodFlow, at: usize, handler: usize) -> Effects {
        let along = round(flow, handler);
        let entry = |block: &TryCatch| block.handler as usize == handler && block.kind.is_some();
        let plain = reach::handled_only(flow);
        let mut nodes = vec![false; flow.len()];
        if blocks(flow).iter().any(entry) {
            for (index, node) in nodes.iter_mut().enumerate() {
                *node = along[index] && plain[index] && !steps_loop(flow, index);
            }
        }
        let rest = round(flow, at + 1);
        let skipped: Vec<bool> =
            (0..flow.len()).map(|index| rest[index] && !along[index] && !steps_loop(flow, index)).collect();
        let (changed, undone) = (changes(program, flow, &nodes), changes(program, flow, &skipped).keys);
        let told = told(program, flow, &nodes);
        Effects { nodes, skipped, changed, undone, told }
    }

    /// What another call left in the fields of the object whose method this is.
    pub fn of_object(flow: &MethodFlow, changed: Changed) -> Effects {
        let none = || vec![false; flow.len()];
        Effects { nodes: none(), skipped: none(), changed, ..Effects::default() }
    }

    /// What a call leaves behind that returned after a failure inside.
    pub fn of_call(flow: &MethodFlow, at: usize, changed: Changed) -> Effects {
        let nodes = (0..flow.len()).map(|node| node == at).collect();
        Effects { nodes, skipped: vec![false; flow.len()], changed, ..Effects::default() }
    }

    /// Whether the node only runs because of the failure.
    pub fn holds(&self, at: usize) -> bool {
        self.nodes[at]
    }

    /// Whether the call at the node takes the exception, or an object the handler put it into.
    pub fn hands_over(&self, program: &Program, flow: &MethodFlow, at: usize) -> bool {
        let known = |one| keys(flow, Some(one)).iter().any(|key| self.told.contains(key));
        flow.operands(at).iter().any(|one| known(one) || exceptions::is_one(program, flow, Some(one)))
    }

    /// Whether a value the node takes shows the failure. A count of what went well does not when it is only tested
    /// against zero.
    pub fn show_at(&self, program: &Program, flow: &MethodFlow, at: usize) -> bool {
        let counts = (i32::from(IFEQ)..=i32::from(IFLE)).contains(&flow.opcode(at));
        let test = flow.jump(at).is_some() || matches!(flow.insn(at).map(|i| &i.operand), Some(Operand::Switch(_)));
        let holds = |key: Key| {
            self.changed.keys.contains(&key)
                || (test && self.changed.fields.contains(&key))
                || (test && !counts && self.undone.contains(&key))
        };
        let stored = |store: usize| {
            self.nodes[store] || (self.skipped[store] && !(counts && flow.insn(store).is_some_and(counted)))
        };
        let shows = |node: usize| {
            if self.nodes[node] || holds(Key::Node(node as u32)) {
                return true;
            }
            if flow.field(node).is_some_and(|field| holds(Key::Field(field.name.to_string()))) {
                return true;
            }
            if origins::is_load(flow, node) {
                let stores = flow.local(node).unwrap_or_default();
                let parameter = flow.var(node).filter(|_| stores.is_empty());
                return stores.iter().any(|store| stored(*store as usize))
                    || parameter.is_some_and(|slot| holds(Key::Parameter(slot)));
            }
            let read = |field| holds(Key::Field(field));
            test && flow.call(node).is_some() && own_reads(program, flow, node).into_iter().any(read)
        };
        let origins = Origins::new(flow);
        flow.operands(at).iter().any(|operand| origins.depends_on(Some(operand), shows))
    }
}

fn counted(insn: &crate::java::bytecode::code::Insn) -> bool {
    matches!(insn.operand, Operand::Iinc { .. })
}

/// The fields that a small method of the same object reads, as a getter does.
fn own_reads(program: &Program, flow: &MethodFlow, at: usize) -> Vec<String> {
    let own = Origins::new(flow).identity(flow.receiver(at)).parameters.contains(0);
    let Some(call) = flow.call(at).filter(|_| own && flow.def().access & ACC_STATIC == 0) else { return Vec::new() };
    let Some((owner, method)) = program.declaration(&call.owner, &call.name, &call.desc) else { return Vec::new() };
    let body = program.flow(&owner, method);
    let reads = (0..body.len()).filter(|at| body.len() < 40 && body.is(*at, GETFIELD));
    reads.filter_map(|at| body.field(at).map(|field| field.name.to_string())).collect()
}

/// The locals on the way into a handler: those before the call that failed.
pub fn into_handler(before: &[Option<Locals>], at: usize) -> Locals {
    before.get(at).cloned().flatten().unwrap_or_default()
}
