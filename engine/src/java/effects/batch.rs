//! `batch/Batching.java`: writes in a loop that are already batched: a session write whose loop flushes every N
//! rounds, and a call that gets a collection the loop fills.
use super::flow::loops::Loop;
use super::flow::method::{MethodFlow, Sources};
use super::flow::origins::{Identity, Origins};
use super::flow::program::Program;
use super::flow::reach;
use crate::java::bytecode::code::opcodes::{ASTORE, GOTO, ICONST_0, ICONST_1, IREM, LREM};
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
/// Fills that can put a whole part in one call.
const BULK_FILLS: &[&str] = &["addAll", "put", "putAll"];
const MOST_FILLS: usize = 8;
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
                Self::declared_before(flow, *slot, found, &identity)
                    && Self::filled_in(flow, &origins, *slot, found)
                    && !self.sent_every_pass(flow, &origins, index, *slot)
            })
        };
        self.around(flow, index).iter().any(filled)
    }

    /// Whether a loop that adds to the list also makes the call in every pass that adds: the list is sent per pass,
    /// not collected into a part. A test of whether the list has an item does not hold the call back.
    fn sent_every_pass(&self, flow: &MethodFlow, origins: &Origins<'_>, call: usize, slot: u32) -> bool {
        let loops = self.program.loops(flow);
        let sent = |found: &Loop| {
            let nested = |at: usize| {
                let inside = |inner: &Loop| inner.start > found.start && inner.end <= found.end;
                loops.iter().any(|inner| inside(inner) && inner.contains(at))
            };
            let fills: Vec<usize> = (found.start..=found.end)
                .filter(|at| Self::fills(flow, origins, slot, *at))
                .collect();
            let one_each = |at: &usize| !nested(*at) && !flow.calls_one_of(*at, BULK_FILLS);
            if fills.is_empty() || fills.len() > MOST_FILLS || !fills.iter().all(one_each) {
                return false;
            }
            let held = |at: usize| Self::item_test_way(flow, origins, slot, (found, call), at);
            let run = |from: usize, enters: &dyn Fn(usize) -> bool| {
                reach::within(flow, from, &held, &|to| found.contains(to) && enters(to))
            };
            let any_way = run(found.start, &|_| true);
            let before = run(found.start, &|to| to != call);
            fills
                .iter()
                .all(|at| any_way[*at] && !(before[*at] && run(*at + 1, &|to| to != call)[found.start]))
        };
        loops.iter().filter(|found| found.contains(call)).any(sent)
    }

    /// For a test of whether the list has an item, the way of its jump that leads on to the call within the pass.
    fn item_test_way(
        flow: &MethodFlow,
        origins: &Origins<'_>,
        slot: u32,
        (found, call): (&Loop, usize),
        jump: usize,
    ) -> Option<bool> {
        let target = flow.jump(jump)?;
        if !Self::has_item_test(flow, origins, slot, jump) {
            return None;
        }
        let in_pass = |to: usize| to != found.start && found.contains(to);
        let leads = |from: usize| in_pass(from) && reach::within(flow, from, &|_| None, &in_pass)[call];
        match (leads(target), leads(jump + 1)) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    }

    /// Whether the jump tests `isEmpty()` of the list, or compares its `size()` with 0 or 1.
    fn has_item_test(flow: &MethodFlow, origins: &Origins<'_>, slot: u32, jump: usize) -> bool {
        let all = |operand: &[u32], test: &dyn Fn(usize) -> bool| {
            !operand.is_empty() && operand.iter().all(|at| test(*at as usize))
        };
        let asks = |at: usize| {
            flow.calls_one_of(at, &["isEmpty", "size"]) && origins.identity(flow.receiver(at)).slots.contains(slot)
        };
        let small = |at: usize| flow.is(at, ICONST_0) || flow.is(at, ICONST_1);
        let operands = flow.operands(jump);
        operands.iter().any(|operand| all(operand, &asks))
            && operands
                .iter()
                .all(|operand| all(operand, &asks) || all(operand, &small))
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
                && Self::modulo_guard(flow, &origins, found, index)
        };
        (found.start..=found.end).any(flushes)
    }

    fn session(&self, owner: &str) -> bool {
        self.program.kinds.is_repository(owner) || self.program.index.is_subtype_of_any(owner, CONTEXTS)
    }

    /// Whether a condition before the call, which can jump past it, depends on a remainder.
    fn modulo_guard(flow: &MethodFlow, origins: &Origins<'_>, found: &Loop, call: usize) -> bool {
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

    fn declared_before(flow: &MethodFlow, slot: u32, found: &Loop, identity: &Identity) -> bool {
        let stores = |index: usize| flow.is(index, ASTORE) && flow.var(index) == Some(slot);
        identity.parameters.contains(slot) || (0..found.start).any(stores)
    }

    fn filled_in(flow: &MethodFlow, origins: &Origins<'_>, slot: u32, found: &Loop) -> bool {
        (found.start..=found.end).any(|at| Self::fills(flow, origins, slot, at))
    }

    fn fills(flow: &MethodFlow, origins: &Origins<'_>, slot: u32, at: usize) -> bool {
        flow.calls_one_of(at, FILLS) && origins.identity(flow.receiver(at)).slots.contains(slot)
    }
}
