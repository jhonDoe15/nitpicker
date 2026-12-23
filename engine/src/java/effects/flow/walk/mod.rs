//! `flow/Walker.java`: visits the calls of a method and of the bodies of the function objects it makes, telling
//! the visitor whether a call runs once per element of something, on several threads at once, or later.
mod tables;

use super::lambdas::Use;
use super::method::MethodFlow;
use super::origins::Origins;
use super::program::Program;
use crate::java::bytecode::code::opcodes::{AASTORE, ARETURN, INVOKESTATIC, PUTFIELD, PUTSTATIC};
use crate::java::bytecode::pool::{Const, Member};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use tables::{ASYNC, ITERATING, JOINS, LATER, PARALLEL, SYNCHRONIZATION, Table};

/// `Walker.Ctx`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ctx {
    pub element: bool,
    pub concurrent: bool,
    pub later: bool,
}

impl Ctx {
    pub const NONE: Ctx = Ctx { element: false, concurrent: false, later: false };

    fn each(concurrent: bool) -> Ctx {
        Ctx { element: true, concurrent, later: false }
    }
}

/// `Walker.Visitor`.
pub trait Visitor {
    fn visit(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>, ctx: Ctx);

    /// A method reference without a body in the project, at the node that makes it.
    fn reference(&mut self, _flow: &Rc<MethodFlow>, _index: usize, _target: &Arc<Member>, _ctx: Ctx) {}

    fn skips(&mut self, _flow: &Rc<MethodFlow>, _lambda: &Use) -> bool {
        false
    }

    /// A method or function-object body the walk enters, with what the caller's context makes of it, before its
    /// calls are visited.
    fn enter(&mut self, _flow: &Rc<MethodFlow>, _ctx: Ctx) {}
}

pub struct Walker<'a> {
    program: &'a Program,
    tracking: bool,
    /// Whether a loop over a collection the code fixes runs its body a fixed number of times rather than once per
    /// item (`flow::fixed`), which only the loop rule asks for: a job still needs each item kept apart.
    fixed: bool,
    /// Whether a worker's polling loop (`Loop::polling`) runs its body once per item: the loop rule says no, since the
    /// loop runs for the life of the worker rather than over data.
    polls: bool,
}

fn bare(name: &str) -> &str {
    name.strip_suffix("$default").unwrap_or(name)
}

impl<'a> Walker<'a> {
    pub fn new(program: &'a Program, tracking: bool) -> Walker<'a> {
        Walker { program, tracking, fixed: false, polls: true }
    }

    /// The walker for a rule that counts a loop over a fixed collection as a fixed number of calls.
    pub fn sparing_fixed(self) -> Walker<'a> {
        Walker { fixed: true, ..self }
    }

    /// The walker for a rule that counts a worker's polling loop as a run, not as a loop over items.
    pub fn sparing_polls(self) -> Walker<'a> {
        Walker { polls: false, ..self }
    }

    pub fn walk(&self, flow: &Rc<MethodFlow>, ctx: Ctx, visitor: &mut dyn Visitor) {
        self.walk_in(flow, ctx, visitor, &mut HashSet::new());
    }

    /// A flow that is entered ninth on a path stays on the path for the rest of the walk, as in the Java pass.
    fn walk_in(&self, flow: &Rc<MethodFlow>, ctx: Ctx, visitor: &mut dyn Visitor, path: &mut HashSet<usize>) {
        if !path.insert(flow.id) || path.len() > 8 {
            return;
        }
        visitor.enter(flow, ctx);
        for index in 0..flow.len() {
            if let Some(call) = flow.call(index) {
                visitor.visit(flow, index, call, self.at(flow, index, ctx));
            }
        }
        for lambda in self.program.lambdas(flow).iter() {
            if visitor.skips(flow, lambda) {
                continue;
            }
            let outer = self.at(flow, lambda.index, ctx);
            if self.later(flow, lambda) {
                if self.tracking && (outer.element || outer.later) {
                    let later = Ctx { element: false, concurrent: false, later: true };
                    lambda.bodies.iter().for_each(|body| self.walk_in(body, later, visitor, path));
                }
                continue;
            }
            let inner = self.inner(flow, lambda, outer);
            if let Some(target) = &lambda.reference {
                visitor.reference(flow, lambda.index, target, inner);
            }
            lambda.bodies.iter().for_each(|body| self.walk_in(body, inner, visitor, path));
        }
        path.remove(&flow.id);
    }

    pub fn at(&self, flow: &MethodFlow, index: usize, ctx: Ctx) -> Ctx {
        if !self.tracking || ctx.element {
            return ctx;
        }
        let repeats = |found: &super::loops::Loop| {
            let counted = !(self.fixed && found.fixed) && (self.polls || !found.polling);
            found.contains(index) && !found.paging && counted && !found.attempt(index)
        };
        if self.program.loops(flow).iter().any(repeats) { Ctx::each(ctx.concurrent) } else { ctx }
    }

    fn inner(&self, flow: &MethodFlow, lambda: &Use, base: Ctx) -> Ctx {
        let Some((consumer, call)) =
            lambda.consumer.filter(|_| self.tracking).and_then(|at| Some((at, flow.call(at)?)))
        else {
            return base;
        };
        let fixed = || self.fixed && self.program.fixed_source(flow, flow.receiver(consumer), 0);
        if self.matches(ITERATING, call) && !fixed() {
            let concurrent = PARALLEL.contains(&bare(&call.name)) || self.parallel(flow, consumer, 0);
            return Ctx::each(base.concurrent || concurrent);
        }
        if self.matches(ASYNC, call) && base.element { Ctx::each(true) } else { base }
    }

    pub fn iterating(&self, call: &Member) -> bool {
        self.matches(ITERATING, call)
    }

    pub fn is_async(&self, call: &Member) -> bool {
        self.matches(ASYNC, call)
    }

    pub fn later(&self, flow: &MethodFlow, lambda: &Use) -> bool {
        let Some((consumer, call)) = lambda.consumer.and_then(|at| Some((at, flow.call(at)?))) else { return false };
        if self.matches(LATER, call) || tables::listener(&call.name) {
            return true;
        }
        let future = call.name.ends_with("Async") || &*call.name == "submit";
        future && self.matches(ASYNC, call) && !self.joined(flow) && !self.escapes(flow, consumer)
    }

    fn escapes(&self, flow: &MethodFlow, consumer: usize) -> bool {
        if !flow.analyzed() {
            return false;
        }
        let origins = Origins::new(flow);
        for index in consumer + 1..flow.len() {
            let stored = [ARETURN, PUTFIELD, PUTSTATIC, AASTORE].iter().any(|opcode| flow.is(index, *opcode));
            let passed = flow.call(index).is_some_and(|call| !JOINS.contains(&&*call.name));
            if !stored && !passed {
                continue;
            }
            let operands = flow.operands(index);
            let from = usize::from(passed && !flow.is(index, INVOKESTATIC));
            let made_here = |operand: &&[u32]| origins.identity(Some(operand)).terminals.contains(consumer as u32);
            if operands.iter().skip(from).any(made_here) {
                return true;
            }
        }
        false
    }

    fn synchronization(&self, flow: &MethodFlow, lambda: &Use) -> bool {
        let other = |body: &Rc<MethodFlow>| {
            let registered = self.program.index.is_subtype(body.owner_name(), SYNCHRONIZATION);
            registered && lambda.reference.is_none() && !Arc::ptr_eq(&flow.owner, &body.owner)
        };
        lambda.bodies.iter().any(other)
    }

    /// Whether the function object runs apart from the method that makes it.
    pub fn detached(&self, flow: &MethodFlow, lambda: &Use) -> bool {
        let Some(call) = lambda.consumer.and_then(|at| flow.call(at)) else { return true };
        self.later(flow, lambda) || self.synchronization(flow, lambda) || (self.is_async(call) && !self.joined(flow))
    }

    pub fn joined(&self, flow: &MethodFlow) -> bool {
        let index = &self.program.index;
        let waits = |call: &Member| {
            JOINS.contains(&&*call.name)
                && (index.is_subtype(&call.owner, "java/util/concurrent/Future")
                    || index.is_subtype(&call.owner, "java/util/concurrent/CompletionStage")
                    || call.owner.starts_with("kotlinx/coroutines/")
                    || index.is_subtype(&call.owner, "java/util/concurrent/ExecutorService"))
        };
        let reference = |at: usize| match flow.dynamic(at).and_then(|call| call.arguments.get(1)) {
            Some(Const::Handle(handle)) => JOINS.contains(&&*handle.member.name),
            _ => false,
        };
        (0..flow.len()).any(|at| flow.call(at).is_some_and(|call| waits(call)) || reference(at))
    }

    fn matches(&self, table: Table, call: &Member) -> bool {
        let name = bare(&call.name);
        table.iter().any(|(kind, names)| names.contains(&name) && self.program.index.is_subtype(&call.owner, kind))
    }

    fn parallel(&self, flow: &MethodFlow, call: usize, depth: usize) -> bool {
        if depth > 12 || !flow.analyzed() {
            return false;
        }
        let stream = |source: &u32| {
            let Some(made) = flow.call(*source as usize) else { return false };
            ["parallelStream", "parallel"].contains(&&*made.name)
                || (self.program.index.is_subtype(&made.owner, "java/util/stream/BaseStream")
                    && self.parallel(flow, *source as usize, depth + 1))
        };
        Origins::new(flow).identity(flow.receiver(call)).terminals.items().iter().any(stream)
    }
}
