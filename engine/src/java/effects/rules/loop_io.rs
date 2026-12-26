//! `rules/LoopIo.java`: `IoCallInLoop`, a database or remote call that runs once per element of a loop or of a
//! stream, with the calls that are already batched left out.
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ICONST_1, ILOAD, INVOKESTATIC, ISTORE};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::batch::Batching;
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::loops::Loop;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::reach::handled_only;
use crate::java::effects::flow::spared::{deferred, handler_made};
use crate::java::effects::flow::walk::{Ctx, Visitor, Walker};
use crate::java::effects::kinds::summaries::{self, Summaries};
use crate::java::effects::kinds::table::{DATABASE, MESSAGE, REMOTE};
use crate::java::effects::kinds::targets::Call;
use crate::java::effects::memo::Memo;
use crate::java::effects::report::Report;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

mod made;
mod parcels;
mod plain;
mod pure;
pub mod runs;
mod slices;

pub const RULE: &str = "IoCallInLoop";
const BATCH: &[&str] = &[
    "saveAll",
    "saveAllAndFlush",
    "deleteAll",
    "deleteAllById",
    "deleteAllInBatch",
    "deleteAllByIdInBatch",
    "findAllById",
    "batchUpdate",
    "batchInsert",
    "batchStore",
    "insertMany",
    "bulkWrite",
    "bulkOps",
    "multiGet",
    "multiSet",
    "batchGetItem",
    "batchWriteItem",
    "sendMessageBatch",
    "publishBatch",
    "executeBatch",
    "executeLargeBatch",
    "executePipelined",
    "mget",
    "mset",
    "hmget",
    "hmset",
    "findAllByIdIn",
];
const WRITE_BEHIND: &[&str] = &["EntityManager.persist()", "EntityManager.remove()"];
const COLLECTIONS: &[&str] = &["java/util/Collection", "java/lang/Iterable", "java/util/Map"];

struct LoopIo<'a> {
    program: &'a Program,
    batching: Batching<'a>,
    memo: Memo<'a>,
    summaries: &'a Summaries,
    report: &'a mut Report,
    /// Whether the walk entered each body once per item of something, by flow id.
    entered: HashMap<usize, bool>,
    /// Whether the method that makes each function-object body runs per item where it makes it, by flow id.
    outer: HashMap<usize, bool>,
    /// How many parameters each function-object body declares, by flow id; the ones before are captured locals.
    declared: HashMap<usize, usize>,
    /// The function-object bodies run once per part of a known partition, by flow id.
    partitioned: HashSet<usize>,
    /// The nodes of each method that only a `catch` handler reaches, by flow id (`flow::spared`).
    handled: HashMap<usize, Rc<Vec<bool>>>,
    quiet: HashMap<String, Option<Vec<String>>>,
}

pub fn run(program: &Program, summaries: &Summaries, report: &mut Report) {
    let walker = Walker::new(program, true).sparing_fixed().sparing_polls();
    let (batching, memo) = (Batching::new(program), Memo::new(program));
    let (entered, outer, declared) = (HashMap::new(), HashMap::new(), HashMap::new());
    let (handled, quiet, partitioned) = (HashMap::new(), HashMap::new(), HashSet::new());
    let mut rule = LoopIo {
        program,
        batching,
        memo,
        summaries,
        report,
        entered,
        outer,
        declared,
        partitioned,
        handled,
        quiet,
    };
    for entry in program.entries().iter() {
        walker.walk(entry, Ctx::NONE, &mut rule);
    }
}

impl Visitor for LoopIo<'_> {
    fn visit(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>, ctx: Ctx) {
        if self.memo.guarded(flow, index) {
            return;
        }
        if self.memo.keyed(flow, index) || self.only_handled(flow, index) {
            let direct = runs::direct(self.program, &call.owner, &call.name, &call.desc).filter(|_| ctx.element);
            if let Some(direct) = direct {
                self.report.cover(RULE, flow, index, direct, "loop", false);
            }
            return;
        }
        let batched = || self.chunked(flow, index, call) || self.stepped(flow, index) || self.paged_walk(flow, index);
        if ctx.element && !batched() {
            self.check(flow, index, call, ctx);
        } else if ctx.later
            && let Some(direct) = runs::direct(self.program, &call.owner, &call.name, &call.desc)
        {
            self.report.cover(RULE, flow, index, direct, "later", false);
        }
    }

    fn reference(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>, ctx: Ctx) {
        let chunk = descriptor::arguments(&target.desc)
            .iter()
            .any(|kind| self.collection(kind));
        let quiet = self.memo.guarded(flow, index) || self.memo.keyed(flow, index) || self.only_handled(flow, index);
        if ctx.element && !chunk && !quiet {
            self.check(flow, index, target, ctx);
        }
    }

    fn skips(&mut self, flow: &Rc<MethodFlow>, lambda: &Use) -> bool {
        let at = lambda.index;
        let handled = self.only_handled(flow, at) && handler_made(self.program, flow, lambda);
        if handled || deferred(self.program, flow, lambda) || self.memo.keyed_once(flow, lambda) {
            return true;
        }
        let per_item = |found: &&Loop| !found.paging && !found.fixed && !found.polling;
        let looped = self
            .program
            .loops(flow)
            .iter()
            .filter(per_item)
            .any(|found| found.repeats(at));
        let outer = looped || self.entered.get(&flow.id).copied().unwrap_or(false);
        let parts = Self::over_parts(flow, lambda);
        for body in &lambda.bodies {
            self.outer.insert(body.id, outer);
            let all = descriptor::argument_count(&body.def().desc);
            let receiver = usize::from(body.def().access & ACC_STATIC == 0);
            let anonymous = self.program.anonymous(body.owner_name());
            let declared = if anonymous {
                all
            } else {
                (all + receiver).saturating_sub(lambda.captured)
            };
            self.declared.insert(body.id, declared);
            if parts {
                self.partitioned.insert(body.id);
            }
        }
        self.memo.once(flow, lambda)
    }

    fn enter(&mut self, flow: &Rc<MethodFlow>, ctx: Ctx) {
        self.entered.insert(flow.id, ctx.element);
    }
}

impl LoopIo<'_> {
    /// Whether the lambda is run over the parts of a known partition.
    fn over_parts(flow: &MethodFlow, lambda: &Use) -> bool {
        let steps = ["forEach", "forEachOrdered", "map", "flatMap"];
        lambda
            .consumer
            .filter(|at| flow.analyzed() && flow.calls_one_of(*at, &steps))
            .is_some_and(|at| slices::partitions::partitioned(flow, &Origins::new(flow), flow.receiver(at)))
    }

    /// Whether the one loop around the call walks counted pages and the call asks for the page.
    fn paged_walk(&self, flow: &MethodFlow, index: usize) -> bool {
        let origins = Origins::new(flow);
        flow.analyzed()
            && self
                .repeat(flow, &origins, index)
                .is_some_and(|repeat| repeat.walks_pages(index))
    }

    fn only_handled(&mut self, flow: &MethodFlow, index: usize) -> bool {
        let handled = self
            .handled
            .entry(flow.id)
            .or_insert_with(|| Rc::new(handled_only(flow)));
        handled.get(index).copied().unwrap_or(false)
    }

    fn check(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>, ctx: Ctx) {
        let (owner, name, desc) = (&*target.owner, &*target.name, &*target.desc);
        if owner == flow.owner_name() && self.program.anonymous(owner) {
            return;
        }
        let direct = runs::direct(self.program, owner, name, desc);
        let call = Call {
            flow: flow.clone(),
            index,
            target: target.clone(),
        };
        let form = if ctx.concurrent { "concurrent" } else { "loop" };
        let mut path = vec![summaries::label(owner, name, desc)];
        let kind = direct.or_else(|| {
            let helper = self.summaries.reached(self.program, &call);
            let kind = [DATABASE, REMOTE].into_iter().find(|kind| helper.contains(kind))?;
            path.extend(helper.get(kind).into_iter().flat_map(|rest| rest.iter().cloned()));
            Some(kind)
        });
        let Some(kind) = kind else {
            self.cover_plain(&call, form);
            return;
        };
        let last = path.last().cloned().unwrap_or_default();
        let is_batched = batched(name, &last) || (direct.is_some() && self.is_stepped(flow, index));
        let exempt = kind == MESSAGE || is_batched || (ctx.concurrent && kind != DATABASE);
        if direct.is_some() {
            self.report.cover(RULE, flow, index, kind, form, !exempt);
        }
        if exempt {
            return;
        }
        let detail = format!("{}|{}", flow.name(), path.join(">"));
        let mut extra = vec![("kind", kind.into()), ("form", form.into()), ("path", path.into())];
        if self.program.kinds.is_redis(&last) {
            extra.push(("store", "redis".into()));
        }
        self.report.add(RULE, flow, index, detail, extra);
    }

    /// Notes a call in a loop that reaches nothing outside, when its body was read.
    fn cover_plain(&mut self, call: &Call, form: &str) {
        let target = &call.target;
        let key = program::key(&target.owner, &target.name, &target.desc);
        let known = self
            .quiet
            .entry(key)
            .or_insert_with(|| plain::plain_body(self.program, target));
        if let Some(open) = known {
            self.report.cover_quiet(RULE, &call.flow, call.index, form, open);
        }
    }

    fn is_stepped(&self, flow: &MethodFlow, index: usize) -> bool {
        let call = flow.call(index);
        call.is_some_and(|at| self.batching.flushed_in_steps(flow, index, at))
    }

    /// Whether the call gets a part of a list in a map or parameter object, or a collection that is the element of the
    /// loop that repeats it (or a slice it strides through, or the element of the lambda run per element), or that the
    /// loop fills.
    fn chunked(&self, flow: &MethodFlow, index: usize, call: &Member) -> bool {
        if !flow.analyzed() {
            return false;
        }
        let origins = Origins::new(flow);
        let repeat = self.repeat(flow, &origins, index);
        let element = |value| match &repeat {
            Some(repeat) => repeat.element(value),
            None => self.lambda_element(flow, &origins, index, value),
        };
        let passes_chunk = |(position, kind): (usize, &&str)| {
            let argument = flow.argument(index, position);
            self.collection(kind) && (element(argument) || self.batching.accumulated(flow, index, argument))
        };
        descriptor::arguments(&call.desc).iter().enumerate().any(passes_chunk)
            || self.parcelled(flow, &origins, index, repeat.as_ref())
    }

    /// Whether the call ends a query chain that pages with an offset that moves and a page size above one, that is
    /// given a part of a list in one of its steps, or that runs a
    /// query that a `setParameter` in the chain or a statement of its own gives a slice of the loop (`Repeat::slices`).
    fn stepped(&self, flow: &MethodFlow, index: usize) -> bool {
        if !flow.analyzed() {
            return false;
        }
        let origins = Origins::new(flow);
        let repeat = self.repeat(flow, &origins, index);
        let (mut first, mut max, mut current) = (false, false, index);
        let terminals = |at: usize| origins.identity(flow.receiver(at)).terminals.items().to_vec();
        let mut query: Vec<usize> = terminals(index).into_iter().map(|at| at as usize).collect();
        for _ in 0..8 {
            if flow.call(current).is_none() || flow.is(current, INVOKESTATIC) {
                break;
            }
            let receivers = origins.identity(flow.receiver(current)).terminals;
            let Some(previous) = receivers
                .items()
                .iter()
                .rev()
                .find(|terminal| flow.call(**terminal as usize).is_some())
            else {
                break;
            };
            let previous = *previous as usize;
            let Some(step) = flow.call(previous) else {
                break;
            };
            if self.parcelled(flow, &origins, previous, repeat.as_ref()) {
                return true;
            }
            query.push(previous);
            query.extend(terminals(previous).into_iter().map(|at| at as usize));
            first |= &*step.name == "setFirstResult" && self.advancing_argument(flow, &origins, previous, step);
            max |= &*step.name == "setMaxResults" && !Self::single(flow, &origins, previous);
            current = previous;
        }
        (first && max) || repeat.is_some_and(|repeat| repeat.slices(index, &query))
    }

    fn advancing_argument(&self, flow: &MethodFlow, origins: &Origins<'_>, index: usize, step: &Member) -> bool {
        let moves =
            |position: usize| origins.depends_on(flow.argument(index, position), |at| self.advancing(flow, index, at));
        (0..descriptor::argument_count(&step.desc)).any(moves)
    }

    fn single(flow: &MethodFlow, origins: &Origins<'_>, index: usize) -> bool {
        let terminals = origins.identity(flow.argument(index, 0)).terminals;
        !terminals.is_empty() && terminals.items().iter().all(|at| flow.is(*at as usize, ICONST_1))
    }

    /// Whether `at` loads an int local that a loop around the call changes.
    fn advancing(&self, flow: &MethodFlow, call: usize, at: usize) -> bool {
        let Some(slot) = flow.var(at).filter(|_| flow.is(at, ILOAD)) else {
            return false;
        };
        let changes = |next: usize| match flow.insn(next).map(|insn| &insn.operand) {
            Some(Operand::Iinc { var, .. }) => u32::from(*var) == slot,
            Some(Operand::Var(var)) => flow.is(next, ISTORE) && u32::from(*var) == slot,
            _ => false,
        };
        self.program
            .loops(flow)
            .iter()
            .any(|found| found.contains(call) && (found.start..=found.end).any(changes))
    }

    /// Whether a type descriptor is an array or a collection.
    fn collection(&self, kind: &str) -> bool {
        let class = kind.strip_prefix('L').and_then(|name| name.strip_suffix(';'));
        kind.starts_with('[') || class.is_some_and(|name| self.program.index.is_subtype_of_any(name, COLLECTIONS))
    }
}

/// Whether a call named `name`, or the last call of its path, sends many elements at once or later.
fn batched(name: &str, last: &str) -> bool {
    let start = last.find('.').map_or(0, |dot| dot + 1);
    let last_name = last.get(start..last.find('(').unwrap_or(0)).unwrap_or("");
    BATCH.contains(&name) || BATCH.contains(&last_name) || WRITE_BEHIND.contains(&last)
}
