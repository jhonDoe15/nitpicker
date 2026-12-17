//! What ties a collection a call takes to the loop that repeats the call: the loop's own element, a slice of a list
//! it steps through, or the parameter of a lambda run once per element. Only the one loop whose passes repeat the
//! call counts, and only in a body the walk did not enter per item of something else; anything else is per item.
use super::LoopIo;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{GOTO, IADD, IALOAD, ILOAD, ISTORE, JSR, SALOAD};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;

/// The calls that cut a list into slices, for an inner loop that takes the slice's elements.
const SLICES: &[&str] = &["subList", "partition", "chunked", "windowed"];
/// The calls that give a list of the slices of a list.
const PARTS: &[&str] = &["partition", "chunked", "windowed"];
/// The calls that copy a collection or stream over it and keep its elements.
const COPIES: &[&str] = &[
    "copyOf", "toList", "toSet", "toMutableList", "unmodifiableList", "asList", "copyOfRange", "stream", "map",
    "filter", "distinct", "sorted", "collect", "boxed", "mapToObj", "mapToLong", "mapToInt",
];

/// The loop whose passes repeat a call, and what the loops of its method are.
pub(super) struct Repeat<'f> {
    program: &'f Program,
    flow: &'f MethodFlow,
    origins: &'f Origins<'f>,
    loops: Vec<Loop>,
    found: Loop,
}

impl LoopIo<'_> {
    /// The only loop around the call that repeats it (not a paging, fixed or retry loop), when the walk did not
    /// enter the method per item of something else.
    pub(super) fn repeat<'f>(
        &'f self,
        flow: &'f MethodFlow,
        origins: &'f Origins<'f>,
        index: usize,
    ) -> Option<Repeat<'f>> {
        let loops: Vec<Loop> = self.program.loops(flow).iter().cloned().collect();
        let repeats =
            |found: &&Loop| found.contains(index) && !found.paging && !found.fixed && !found.attempt(index);
        let mut around = loops.iter().filter(repeats);
        let found = around.next()?.clone();
        let entered = self.entered.get(&flow.id).copied().unwrap_or(false);
        (around.next().is_none() && !entered).then_some(Repeat { program: self.program, flow, origins, loops, found })
    }

    /// Whether the call runs in a lambda body run once per element, with no loop of its own around it, and the
    /// value is (a copy of) the last parameter the body declares: the element, or the group of a `Map.forEach`, or
    /// the key or value of that parameter when it is a map entry
    /// (`entrySet().stream().flatMap(e -> load(e.getValue()))`).
    pub(super) fn lambda_element(
        &self,
        flow: &MethodFlow,
        origins: &Origins<'_>,
        index: usize,
        value: Option<Sources<'_>>,
    ) -> bool {
        let loops = self.program.loops(flow);
        let repeated = loops.iter().any(|found| found.contains(index) && !found.paging && !found.fixed);
        let (entered, outer) = (self.entered.get(&flow.id).copied(), self.outer.get(&flow.id).copied());
        let declared = self.declared.get(&flow.id).copied().unwrap_or(0);
        let parameters = descriptor::argument_count(&flow.def().desc);
        let last = |value: Option<Sources<'_>>| {
            origins.identity(value).parameters.contains(flow.parameter_slot(parameters.saturating_sub(1)))
        };
        let entry_part = |value: Option<Sources<'_>>| {
            let part = |at: &u32| {
                let call = flow.call(*at as usize).filter(|call| matches!(&*call.name, "getKey" | "getValue"));
                let entry = call.is_some_and(|call| self.program.index.is_subtype(&call.owner, "java/util/Map$Entry"));
                entry && last(flow.receiver(*at as usize))
            };
            let terminals = origins.identity(value).terminals;
            !terminals.is_empty() && terminals.items().iter().all(part)
        };
        let by_element = !repeated && entered == Some(true) && outer == Some(false) && declared > 0;
        by_element && copied(flow, origins, value, 0, &|value| last(value) || entry_part(value))
    }
}

impl Repeat<'_> {
    /// Whether the value is (a copy of) the loop's own element, or a slice of a list the loop strides through.
    pub(super) fn element(&self, value: Option<Sources<'_>>) -> bool {
        let taken = |value: Option<Sources<'_>>| {
            let terminals = self.origins.identity(value).terminals;
            terminals.items().iter().any(|at| self.own(*at as usize) || self.strided(*at as usize))
        };
        copied(self.flow, self.origins, value, 0, &taken)
    }

    /// Whether the loop steps through slices and a `setParameter` in it on the query the call runs gives the query
    /// the slice: a `subList` from a local the loop strides by more than one (`setParameter("sought",
    /// sought.subList(from, to))`), or the loop's own element over what `partition`, `chunked` or `windowed`
    /// returns. Elements of the slice may feed it from a loop of their own that the call is not in (a multi-row
    /// statement run once per slice); any other element the loop takes makes it per item.
    pub(super) fn slices(&self, index: usize, query: &[usize]) -> bool {
        let (flow, origins) = (self.flow, self.origins);
        let sliced = |value: Option<Sources<'_>>| origins.depends_on(value, |at| named(flow, at, SLICES));
        let apart = |at: usize| self.loops.iter().any(|other| other.contains(at) && !other.contains(index));
        let only_slices = |at: usize| {
            !self.program.element(flow, at)
                || self.part(at)
                || (apart(at) && flow.operands(at).iter().any(|operand| sliced(Some(operand))))
        };
        let takes = |value: Option<Sources<'_>>| {
            let terminals = origins.identity(value).terminals;
            let parted = terminals.items().iter().any(|at| self.part(*at as usize));
            parted || origins.depends_on(value, |at| self.strided(at))
        };
        let sets = |at: usize| {
            let Some(step) = flow.call(at).filter(|step| &*step.name == "setParameter") else {
                return false;
            };
            let made = origins.identity(flow.receiver(at)).terminals;
            let same = query.contains(&at) || made.items().iter().any(|made| query.contains(&(*made as usize)));
            same && (0..descriptor::argument_count(&step.desc)).any(|position| takes(flow.argument(at, position)))
        };
        let range = || self.found.start..=self.found.end;
        range().all(only_slices) && range().any(sets)
    }

    /// Whether the node is the loop's own element and one slice of what `partition`, `chunked` or `windowed` gave.
    fn part(&self, at: usize) -> bool {
        let (flow, origins) = (self.flow, self.origins);
        let made_by = |value: Option<Sources<'_>>, names: &[&str]| {
            origins.identity(value).terminals.items().iter().any(|made| named(flow, *made as usize, names))
        };
        let iterator = |made: &u32| {
            named(flow, *made as usize, &["iterator"]) && made_by(flow.receiver(*made as usize), PARTS)
        };
        let receiver = flow.receiver(at);
        self.own(at) && (made_by(receiver, PARTS) || origins.identity(receiver).terminals.items().iter().any(iterator))
    }

    /// Whether the node is an element the loop takes itself on each pass, in no loop inside it: `next` on the
    /// iterator whose `hasNext` it tests, `get` or an array load at the index it counts with, or the key or value of
    /// such an entry.
    fn own(&self, at: usize) -> bool {
        self.taken(at, &mut Vec::new())
    }

    /// `own`, through the entries an entry came from; an entry taken from one it already passed through (`entry =
    /// entry.getValue()` in the loop) is not one the loop takes itself.
    fn taken(&self, at: usize, through: &mut Vec<usize>) -> bool {
        let (flow, origins) = (self.flow, self.origins);
        if through.contains(&at) || !self.program.element(flow, at) || !self.innermost(at) {
            return false;
        }
        through.push(at);
        if (i32::from(IALOAD)..=i32::from(SALOAD)).contains(&flow.opcode(at)) {
            return self.counted(flow.operands(at).get(1).copied());
        }
        let Some(call) = flow.call(at) else {
            return false;
        };
        let iterator = origins.identity(flow.receiver(at)).terminals;
        match &*call.name {
            "next" => (self.found.start..=self.found.end).any(|test| {
                let tested = origins.identity(flow.receiver(test)).terminals;
                named(flow, test, &["hasNext"]) && tested.items() == iterator.items()
            }),
            "get" => self.counted(flow.argument(at, 0)),
            _ => iterator.items().iter().any(|entry| self.taken(*entry as usize, through)),
        }
    }

    /// Whether the value depends on the loop's counter: a local it changes once a pass and tests to leave.
    fn counted(&self, value: Option<Sources<'_>>) -> bool {
        let flow = self.flow;
        let iinc = |step: usize| matches!(flow.insn(step).map(|insn| &insn.operand), Some(Operand::Iinc { .. }));
        let counter = |at: usize| {
            let slot = flow.var(at).filter(|_| flow.is(at, ILOAD));
            slot.is_some_and(|slot| self.step(slot).is_some_and(iinc))
        };
        self.origins.depends_on(value, counter)
    }

    /// Whether the node is a `subList` from a local the loop moves by more than one each pass: `from += 500`, or
    /// `from = from + span` where `span` is the width of the slice.
    fn strided(&self, at: usize) -> bool {
        let flow = self.flow;
        if !named(flow, at, &["subList"]) {
            return false;
        }
        let width = flow.argument(at, 1);
        let reads = |load: usize, slot: u32| flow.is(load, ILOAD) && flow.var(load) == Some(slot);
        let wide = |slot: u32| self.origins.depends_on(width, |load| reads(load, slot));
        self.origins.depends_on(flow.argument(at, 0), |load| {
            let Some(slot) = flow.var(load).filter(|_| flow.is(load, ILOAD)) else {
                return false;
            };
            let Some(step) = self.step(slot) else {
                return false;
            };
            match flow.insn(step).map(|insn| &insn.operand) {
                Some(Operand::Iinc { by, .. }) => *by > 1,
                _ => self.added(step, slot).is_some_and(|added| added.0 > 1 || added.1.is_some_and(wide)),
            }
        })
    }

    /// The one node in the loop that changes the local, when it is in no loop inside this one and the loop tests
    /// the local to leave.
    fn step(&self, slot: u32) -> Option<usize> {
        let flow = self.flow;
        let changes = |at: &usize| match flow.insn(*at).map(|insn| &insn.operand) {
            Some(Operand::Iinc { var, .. }) => u32::from(*var) == slot,
            Some(Operand::Var(var)) => flow.is(*at, ISTORE) && u32::from(*var) == slot,
            _ => false,
        };
        let mut steps = (self.found.start..=self.found.end).filter(changes);
        let step = steps.next().filter(|step| self.innermost(*step))?;
        let tests = |at: usize| {
            let conditional = flow.jump(at).filter(|_| !flow.is(at, GOTO) && !flow.is(at, JSR));
            let leaves = conditional.is_some_and(|target| !self.found.contains(target) || target == self.found.start);
            let reads = |load: usize| flow.is(load, ILOAD) && flow.var(load) == Some(slot);
            leaves && flow.operands(at).iter().any(|operand| self.origins.depends_on(Some(operand), reads))
        };
        (steps.next().is_none() && (self.found.start..=self.found.end).any(tests)).then_some(step)
    }

    /// What a store adds to the local it reads, `local = local + c`: a constant `c`, or the slot of a local the loop
    /// does not change.
    fn added(&self, store: usize, slot: u32) -> Option<(i32, Option<u32>)> {
        let (flow, origins) = (self.flow, self.origins);
        let only = |value: Option<Sources<'_>>| match origins.identity(value).terminals.items() {
            [single] => Some(*single as usize),
            _ => None,
        };
        let sum = only(flow.operands(store).first().copied()).filter(|sum| flow.is(*sum, IADD))?;
        let operands = flow.operands(sum);
        let [left, right] = operands.as_slice() else {
            return None;
        };
        // The sum's own operands, not their origins: an origin walks a load back to the local's stores.
        let direct = |value: &Sources<'_>| match value {
            [single] => Some(*single as usize),
            _ => None,
        };
        let reads = |value: &Sources<'_>, wanted: u32| {
            direct(value).is_some_and(|load| flow.is(load, ILOAD) && flow.var(load) == Some(wanted))
        };
        let other = if reads(left, slot) { right } else if reads(right, slot) { left } else { return None };
        let at = direct(other)?;
        if let Some(constant) = int_constant(flow, at) {
            return Some((constant, None));
        }
        let kept = flow.var(at).filter(|_| flow.is(at, ILOAD)).filter(|other| self.step_any(*other).is_none())?;
        Some((0, Some(kept)))
    }

    /// Any node in the loop that stores into the local.
    fn step_any(&self, slot: u32) -> Option<usize> {
        let flow = self.flow;
        (self.found.start..=self.found.end).find(|at| match flow.insn(*at).map(|insn| &insn.operand) {
            Some(Operand::Iinc { var, .. }) => u32::from(*var) == slot,
            Some(Operand::Var(var)) => flow.is(*at, ISTORE) && u32::from(*var) == slot,
            _ => false,
        })
    }

    /// Whether the smallest loop around the node is this one.
    fn innermost(&self, at: usize) -> bool {
        let inner = self.loops.iter().filter(|other| other.contains(at)).min_by_key(|other| other.end - other.start);
        inner.is_some_and(|inner| inner.start == self.found.start && inner.end == self.found.end)
    }
}

/// Whether the node calls a method of one of the names.
fn named(flow: &MethodFlow, at: usize, names: &[&str]) -> bool {
    flow.call(at).is_some_and(|call| names.contains(&&*call.name))
}

/// Whether the value, or what a chain of copies or streams copies it from, passes the test.
fn copied(
    flow: &MethodFlow,
    origins: &Origins<'_>,
    value: Option<Sources<'_>>,
    depth: usize,
    test: &dyn Fn(Option<Sources<'_>>) -> bool,
) -> bool {
    if test(value) {
        return true;
    }
    let terminals = origins.identity(value).terminals;
    let copy = |at: &u32| {
        let at = *at as usize;
        let source = flow.operands(at).first().copied().filter(|_| depth < 6 && named(flow, at, COPIES));
        source.is_some_and(|source| copied(flow, origins, Some(source), depth + 1, test))
    };
    terminals.items().iter().any(copy)
}
