//! `batch/Batching.java`: writes in a loop that are already batched: a session write whose loop flushes every N
//! rounds, and a call that gets a collection the loop fills.
use super::flow::loops::Loop;
use super::flow::method::{MethodFlow, Sources};
use super::flow::origins::{Identity, Origins};
use super::flow::program::Program;
use crate::java::bytecode::code::opcodes::{ASTORE, GOTO, IREM, LREM};
use crate::java::bytecode::pool::Member;

const WRITES: &[&str] = &[
    "persist",
    "merge",
    "save",
    "saveAndFlush",
    "remove",
    "delete",
    "flush",
    "clear",
    "detach",
];
const SESSIONS: &[&str] = &["flush", "clear"];
const FILLS: &[&str] = &["add", "addAll", "put", "putAll", "append", "offer", "push"];
const CONTEXTS: &[&str] = &[
    "jakarta/persistence/EntityManager",
    "javax/persistence/EntityManager",
    "org/hibernate/SharedSessionContract",
];

pub struct Batching<'a> {
    program: &'a Program,
}

impl<'a> Batching<'a> {
    pub fn new(program: &'a Program) -> Batching<'a> {
        Batching { program }
    }

    pub fn flushed_in_steps(&self, flow: &MethodFlow, index: usize, call: &Member) -> bool {
        if !WRITES.contains(&&*call.name) || !flow.analyzed() {
            return false;
        }
        self.around(flow, index)
            .iter()
            .any(|found| self.guarded_flush(flow, found))
    }

    pub fn accumulated(&self, flow: &MethodFlow, index: usize, value: Option<Sources<'_>>) -> bool {
        let origins = Origins::new(flow);
        let identity = origins.identity(value);
        let filled = |found: &Loop| {
            let slots = identity.slots.items().iter();
            slots.clone().any(|slot| {
                self.declared_before(flow, *slot, found, &identity)
                    && self.filled_in(flow, &origins, *slot, found)
                    && !self.sent_while_rebuilt(flow, index, *slot, found)
            })
        };
        self.around(flow, index).iter().any(filled)
    }

    /// Whether each pass of an outer loop makes the list anew and every pass of the loop that fills it sends it:
    /// `for part { ids = new ArrayList(); for item : part { ids.add(item); query(ids); } }` runs once per item.
    fn sent_while_rebuilt(&self, flow: &MethodFlow, call: usize, slot: u32, found: &Loop) -> bool {
        let outer = self
            .around(flow, call)
            .into_iter()
            .filter(|outer| outer.start < found.start);
        let rebuilt = outer
            .filter(|outer| outer.end >= found.end)
            .any(|outer| (outer.start..found.start).any(|at| flow.is(at, ASTORE) && flow.var(at) == Some(slot)));
        let skips = |at: usize| flow.jump(at).is_some_and(|target| target > call && target <= found.end);
        rebuilt && !(found.start..call).any(|at| !flow.is(at, GOTO) && skips(at))
    }

    fn around(&self, flow: &MethodFlow, index: usize) -> Vec<Loop> {
        self.program
            .loops(flow)
            .iter()
            .filter(|found| found.contains(index))
            .cloned()
            .collect()
    }

    fn guarded_flush(&self, flow: &MethodFlow, found: &Loop) -> bool {
        let origins = Origins::new(flow);
        let flushes = |index: usize| {
            let Some(call) = flow.call(index) else { return false };
            SESSIONS.contains(&&*call.name)
                && self.session(&call.owner)
                && self.modulo_guard(flow, &origins, found, index)
        };
        (found.start..=found.end).any(flushes)
    }

    fn session(&self, owner: &str) -> bool {
        self.program.kinds.is_repository(owner) || self.program.index.is_subtype_of_any(owner, CONTEXTS)
    }

    /// Whether a condition before the call, which can jump past it, depends on a remainder.
    fn modulo_guard(&self, flow: &MethodFlow, origins: &Origins<'_>, found: &Loop, call: usize) -> bool {
        let remainder = |at: usize| flow.is(at, IREM) || flow.is(at, LREM);
        let guards = |index: usize| {
            let skips = flow.jump(index).is_some_and(|target| target > call) && !flow.is(index, GOTO);
            skips
                && flow
                    .operands(index)
                    .iter()
                    .any(|operand| origins.depends_on(Some(operand), remainder))
        };
        (found.start..call).any(guards)
    }

    fn declared_before(&self, flow: &MethodFlow, slot: u32, found: &Loop, identity: &Identity) -> bool {
        let stores = |index: usize| flow.is(index, ASTORE) && flow.var(index) == Some(slot);
        identity.parameters.contains(slot) || (0..found.start).any(stores)
    }

    fn filled_in(&self, flow: &MethodFlow, origins: &Origins<'_>, slot: u32, found: &Loop) -> bool {
        let fills = |index: usize| {
            let named = flow.call(index).is_some_and(|call| FILLS.contains(&&*call.name));
            named && origins.identity(flow.receiver(index)).slots.contains(slot)
        };
        (found.start..=found.end).any(fills)
    }
}
