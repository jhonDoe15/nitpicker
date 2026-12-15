//! `rules/LoopIo.java`: `IoCallInLoop`, a database or remote call that runs once per element of a loop or of a
//! stream, with the calls that are already batched left out, and those only an exception handler reaches.
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ICONST_1, ILOAD, INVOKESTATIC, ISTORE};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::batch::Batching;
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::walk::{Ctx, Visitor, Walker};
use crate::java::effects::kinds::summaries::{self, Call, Summaries};
use crate::java::effects::kinds::table::{DATABASE, MESSAGE, REMOTE};
use crate::java::effects::memo::Memo;
use crate::java::effects::report::Report;
use std::rc::Rc;
use std::sync::Arc;

pub const RULE: &str = "IoCallInLoop";
const BATCH: &[&str] = &[
    "saveAll", "saveAllAndFlush", "deleteAll", "deleteAllById", "deleteAllInBatch", "deleteAllByIdInBatch",
    "findAllById", "batchUpdate", "batchInsert", "batchStore", "insertMany", "bulkWrite", "bulkOps", "multiGet",
    "multiSet", "batchGetItem", "batchWriteItem", "sendMessageBatch", "publishBatch", "executeBatch",
    "executeLargeBatch", "executePipelined", "mget", "mset", "hmget", "hmset", "findAllByIdIn",
];
const WRITE_BEHIND: &[&str] = &["EntityManager.persist()", "EntityManager.remove()"];
const CHUNKS: &[&str] = &["subList", "partition", "chunked", "windowed", "split"];
/// The calls that cut a list into slices, for a `setParameter` that takes one (`split` cuts a string, not a list).
const SLICES: &[&str] = &["subList", "partition", "chunked", "windowed"];
const COPIES: &[&str] = &[
    "copyOf", "toList", "toSet", "toMutableList", "unmodifiableList", "asList", "copyOfRange", "stream", "map",
    "filter", "distinct", "sorted", "collect", "boxed", "mapToObj", "mapToLong", "mapToInt",
];
const COLLECTIONS: &[&str] = &["java/util/Collection", "java/lang/Iterable", "java/util/Map"];

struct LoopIo<'a> {
    program: &'a Program,
    batching: Batching<'a>,
    memo: Memo<'a>,
    summaries: &'a Summaries,
    report: &'a mut Report,
}

pub fn run(program: &Program, summaries: &Summaries, report: &mut Report) {
    let walker = Walker::new(program, true);
    let mut rule = LoopIo { program, batching: Batching::new(program), memo: Memo::new(program), summaries, report };
    for entry in program.entries() {
        walker.walk(&entry, Ctx::NONE, &mut rule);
    }
}

impl Visitor for LoopIo<'_> {
    fn visit(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>, ctx: Ctx) {
        if ctx.exceptional || self.memo.guarded(flow, index) {
            return;
        }
        if ctx.element && !self.chunked(flow, index, call) && !self.stepped(flow, index) {
            self.check(flow, index, call, ctx);
        } else if ctx.later {
            if let Some(direct) = self.program.kinds.direct(&call.owner, &call.name, &call.desc) {
                self.report.cover(RULE, flow, index, direct, "later", false);
            }
        }
    }

    fn reference(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>, ctx: Ctx) {
        let chunk = descriptor::arguments(&target.desc).iter().any(|kind| self.collection(kind));
        if ctx.element && !ctx.exceptional && !chunk && !self.memo.guarded(flow, index) {
            self.check(flow, index, target, ctx);
        }
    }

    fn skips(&mut self, flow: &Rc<MethodFlow>, lambda: &Use) -> bool {
        self.memo.once(flow, lambda)
    }
}

impl LoopIo<'_> {
    fn check(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>, ctx: Ctx) {
        let (owner, name, desc) = (&*target.owner, &*target.name, &*target.desc);
        if owner == flow.owner_name() && self.program.anonymous(owner) {
            return;
        }
        let direct = self.program.kinds.direct(owner, name, desc);
        let call = || Call { flow: flow.clone(), index, target: target.clone() };
        let helper = if direct.is_none() { self.summaries.reached(self.program, &call()) } else { Default::default() };
        let reached = [DATABASE, REMOTE].into_iter().find(|kind| helper.contains(kind));
        let Some(kind) = direct.or(reached) else { return };
        let mut path = vec![summaries::label(owner, name, desc)];
        if direct.is_none() {
            path.extend(helper.get(kind).into_iter().flat_map(|rest| rest.iter().cloned()));
        }
        let last = path.last().cloned().unwrap_or_default();
        let last_name = last.get(last.find('.').map_or(0, |dot| dot + 1)..last.find('(').unwrap_or(0)).unwrap_or("");
        let batch = BATCH.contains(&name) || BATCH.contains(&last_name);
        let stepped =
            direct.is_some() && flow.call(index).is_some_and(|at| self.batching.flushed_in_steps(flow, index, at));
        let write_behind = WRITE_BEHIND.contains(&last.as_str());
        let exempt = kind == MESSAGE || batch || stepped || write_behind || (ctx.concurrent && kind != DATABASE);
        let form = if ctx.concurrent { "concurrent" } else { "loop" };
        if direct.is_some() {
            self.report.cover(RULE, flow, index, kind, form, !exempt);
        }
        if exempt {
            return;
        }
        let detail = format!("{}|{}", flow.name, path.join(">"));
        let mut extra = vec![("kind", kind.into()), ("form", form.into()), ("path", path.into())];
        if self.program.kinds.is_redis(&last) {
            extra.push(("store", "redis".into()));
        }
        self.report.add(RULE, flow, index, detail, extra);
    }

    /// Whether the call gets a collection that is one element of the loop or that the loop fills.
    fn chunked(&self, flow: &MethodFlow, index: usize, call: &Member) -> bool {
        if !flow.analyzed() {
            return false;
        }
        let origins = Origins::new(flow);
        let passes_chunk = |(position, kind): (usize, &&str)| {
            let argument = flow.argument(index, position);
            self.collection(kind)
                && (self.element(flow, &origins, argument) || self.batching.accumulated(flow, index, argument))
        };
        descriptor::arguments(&call.desc).iter().enumerate().any(passes_chunk)
    }

    /// Whether the call ends a query chain that takes a chunk as a parameter or that pages with an offset that
    /// moves and a page size above one, or runs a query that a statement of its own in the loop gives a chunk.
    fn stepped(&self, flow: &MethodFlow, index: usize) -> bool {
        if !flow.analyzed() {
            return false;
        }
        let origins = Origins::new(flow);
        let (mut first, mut max, mut current) = (false, false, index);
        for _ in 0..8 {
            if flow.call(current).is_none() || flow.is(current, INVOKESTATIC) {
                break;
            }
            let receivers = origins.identity(flow.receiver(current)).terminals;
            let Some(previous) =
                receivers.items().iter().rev().find(|terminal| flow.call(**terminal as usize).is_some())
            else {
                break;
            };
            let previous = *previous as usize;
            let Some(step) = flow.call(previous) else { break };
            if &*step.name == "setParameter" && self.chunk_argument(flow, &origins, previous, step) {
                return true;
            }
            first |= &*step.name == "setFirstResult" && self.advancing_argument(flow, &origins, previous, step);
            max |= &*step.name == "setMaxResults" && !self.single(flow, &origins, previous);
            current = previous;
        }
        (first && max) || self.chunk_set(flow, &origins, index)
    }

    /// Whether every loop around the call steps through slices of a list and a `setParameter` on the query the
    /// call runs takes the slice: `query.setParameter("wanted", wanted.subList(from, to))`, or the elements of that
    /// slice one by one in a loop of their own that the call is not in (a multi-row statement run once per slice). A
    /// loop that takes an element from anything else, or a slice element in a loop the call is in, runs it per item.
    fn chunk_set(&self, flow: &MethodFlow, origins: &Origins<'_>, index: usize) -> bool {
        let query = origins.identity(flow.receiver(index)).terminals;
        let slice = |at: usize| flow.call(at).is_some_and(|call| SLICES.contains(&&*call.name));
        let sliced = |value: Option<Sources<'_>>| origins.depends_on(value, slice);
        let sets = |at: usize| {
            let Some(step) = flow.call(at).filter(|step| &*step.name == "setParameter") else { return false };
            let same = origins.identity(flow.receiver(at)).terminals.items().iter().any(|made| query.contains(*made));
            same && (0..descriptor::argument_count(&step.desc)).any(|position| sliced(flow.argument(at, position)))
        };
        let loops = self.program.loops(flow);
        let apart = |at: usize| loops.iter().any(|other| other.contains(at) && !other.contains(index));
        let only_slices = |at: usize| {
            !self.program.element(flow, at)
                || (apart(at) && flow.operands(at).iter().any(|operand| sliced(Some(operand))))
        };
        let steps = |found: &Loop| (found.start..=found.end).all(only_slices) && (found.start..=found.end).any(sets);
        let mut around = loops.iter().filter(|found| found.contains(index)).peekable();
        around.peek().is_some() && around.all(steps)
    }

    fn chunk_argument(&self, flow: &MethodFlow, origins: &Origins<'_>, index: usize, step: &Member) -> bool {
        let chunk = |position: usize| {
            let terminals = origins.identity(flow.argument(index, position)).terminals;
            terminals.items().iter().any(|terminal| self.chunk(flow, origins, *terminal as usize, 0))
        };
        (0..descriptor::argument_count(&step.desc)).any(chunk)
    }

    fn advancing_argument(&self, flow: &MethodFlow, origins: &Origins<'_>, index: usize, step: &Member) -> bool {
        let moves =
            |position: usize| origins.depends_on(flow.argument(index, position), |at| self.advancing(flow, index, at));
        (0..descriptor::argument_count(&step.desc)).any(moves)
    }

    fn single(&self, flow: &MethodFlow, origins: &Origins<'_>, index: usize) -> bool {
        let terminals = origins.identity(flow.argument(index, 0)).terminals;
        !terminals.is_empty() && terminals.items().iter().all(|at| flow.is(*at as usize, ICONST_1))
    }

    /// Whether `at` loads an int local that a loop around the call changes.
    fn advancing(&self, flow: &MethodFlow, call: usize, at: usize) -> bool {
        let Some(slot) = flow.var(at).filter(|_| flow.is(at, ILOAD)) else { return false };
        let changes = |next: usize| match flow.insn(next).map(|insn| &insn.operand) {
            Some(Operand::Iinc { var, .. }) => u32::from(*var) == slot,
            Some(Operand::Var(var)) => flow.is(next, ISTORE) && u32::from(*var) == slot,
            _ => false,
        };
        self.program.loops(flow).iter().any(|found| found.contains(call) && (found.start..=found.end).any(changes))
    }

    /// Whether a type descriptor is an array or a collection.
    fn collection(&self, kind: &str) -> bool {
        let class = kind.strip_prefix('L').and_then(|name| name.strip_suffix(';'));
        kind.starts_with('[') || class.is_some_and(|name| self.program.index.is_subtype_of_any(name, COLLECTIONS))
    }

    /// Whether the value is an element of the loop, a chunk or a copy of one, or the last parameter of a lambda
    /// body (the element, or the group of a `Map.forEach`).
    fn element(&self, flow: &MethodFlow, origins: &Origins<'_>, value: Option<Sources<'_>>) -> bool {
        self.element_at(flow, origins, value, 0)
    }

    fn element_at(&self, flow: &MethodFlow, origins: &Origins<'_>, value: Option<Sources<'_>>, depth: usize) -> bool {
        let identity = origins.identity(value);
        let taken = |terminal: &u32| {
            self.program.element(flow, *terminal as usize) || self.chunk(flow, origins, *terminal as usize, depth)
        };
        if identity.terminals.items().iter().any(taken) {
            return true;
        }
        let body = flow.def().name.contains("lambda$") || self.program.anonymous(flow.owner_name());
        let parameters = descriptor::argument_count(&flow.def().desc);
        body && parameters > 0 && identity.parameters.contains(flow.parameter_slot(parameters - 1))
    }

    /// Whether the node makes a chunk of a collection, or a copy of one or a stream over one that keeps it an
    /// element, a chunk or a group (`entry.getValue().stream().map(...).toList()`).
    fn chunk(&self, flow: &MethodFlow, origins: &Origins<'_>, terminal: usize, depth: usize) -> bool {
        let Some(source) = flow.call(terminal).filter(|_| depth <= 6) else { return false };
        if CHUNKS.contains(&&*source.name) {
            return true;
        }
        let operands = flow.operands(terminal);
        let Some(copied) = operands.first().filter(|_| COPIES.contains(&&*source.name)) else { return false };
        self.element_at(flow, origins, Some(copied), depth + 1)
    }
}
