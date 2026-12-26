//! PMD's `ReachingDefsVisitor` for loops and try statements.
use super::span::{Pass, SpanId};
use std::rc::Rc;

/// The parts of a loop.
#[derive(Default)]
pub struct Loop {
    pub init: Option<u32>,
    pub condition: Option<u32>,
    pub update: Option<u32>,
    pub body: Option<u32>,
    /// Whether the condition is checked before the first round too.
    pub check_first: bool,
    /// The variable of a `for (x : xs)`.
    pub variable: Option<u32>,
}

impl Pass<'_, '_, '_, '_> {
    pub fn looped(&mut self, node: u32, before: SpanId, ring: &Loop) -> SpanId {
        let break_target = self.fork_empty(before);
        let continue_target = self.fork_empty(before);
        self.labels(node, break_target, Some(continue_target));
        self.breaks.unnamed.push(break_target);
        self.continues.unnamed.push(continue_target);
        let before = self.enter_loop(ring, before, break_target);
        let iteration = self.iterate_twice(ring, before, (break_target, continue_target));
        let result = self.pop_targets(node, break_target, continue_target);
        self.absorb(result, Some(iteration));
        if ring.check_first {
            self.absorb(result, Some(before));
        }
        if let Some(variable) = ring.variable {
            self.delete_var(result, super::plain(variable));
        }
        self.spans[result]
            .targets
            .retain(|target| *target != break_target && *target != continue_target);
        result
    }

    fn enter_loop(&mut self, ring: &Loop, before: SpanId, break_target: SpanId) -> SpanId {
        let mut before = self.visit_opt(ring.init, before);
        if ring.check_first && ring.condition.is_some() {
            let condition_true = self.fork_empty(before);
            self.link(before, ring.condition, condition_true, break_target, true);
            before = condition_true;
        }
        if let Some(variable) = ring.variable {
            self.assign(before, super::plain(variable), variable, None);
        }
        before
    }

    fn iterate_twice(&mut self, ring: &Loop, before: SpanId, targets: (SpanId, SpanId)) -> SpanId {
        let (break_target, continue_target) = targets;
        let fork = self.fork(before);
        let mut iteration = self.visit_opt(ring.body, fork);
        self.absorb(iteration, Some(continue_target));
        match ring.variable.map(|variable| (super::plain(variable), variable)) {
            Some((sym, variable)) if self.spans[iteration].table.contains_key(&sym) => {
                self.assign(iteration, sym, variable, None);
            }
            _ => iteration = self.visit_opt(ring.update, iteration),
        }
        self.link(iteration, ring.condition, iteration, break_target, true);
        self.visit_opt(ring.body, iteration)
    }

    fn pop_targets(&mut self, node: u32, break_target: SpanId, continue_target: SpanId) -> SpanId {
        let ctx = self.ctx;
        self.breaks.unnamed.pop();
        self.continues.unnamed.pop();
        let mut total = self.absorb(break_target, Some(continue_target));
        let mut parent = ctx.parent(node);
        while let Some(at) = parent.filter(|at| ctx.is(*at, "LabeledStatement")) {
            let label = ctx.text(at, "Label");
            let named = self.breaks.named.remove(&label);
            total = self.absorb(total, named);
            let named = self.continues.named.remove(&label);
            total = self.absorb(total, named);
            parent = ctx.parent(at);
        }
        total
    }

    pub fn try_statement(&mut self, node: u32, before: SpanId) -> SpanId {
        let finally = self.ctx.kid(node, "FinallyClause");
        let after = self.breakable(node, before, |pass| {
            if finally.is_some() {
                let fork = pass.fork_empty(before);
                pass.spans[before].my_finally = Some(fork);
            }
            pass.try_and_catches(node, before)
        });
        match finally {
            Some(finally) => self.finally(finally, before, after),
            None => after,
        }
    }

    fn try_and_catches(&mut self, node: u32, before: SpanId) -> SpanId {
        let ctx = self.ctx;
        let catches: Vec<u32> = ctx.kids_named(node, "CatchClause").collect();
        let catch_spans: Vec<SpanId> = catches.iter().map(|_| self.fork_empty(before)).collect();
        let mut body = self.fork(before);
        self.spans[body].catches = Rc::new(catch_spans.clone());
        body = self.visit_opt(ctx.kid(node, "ResourceList"), body);
        body = self.visit_opt(ctx.kid(node, "Block"), body);
        self.spans[body].catches = Rc::new(Vec::new());
        let mut exceptional = None;
        for (catch, span) in catches.into_iter().zip(catch_spans) {
            self.absorb(span, Some(body));
            let current = self.visit(catch, span);
            exceptional = Some(self.absorb(current, exceptional));
        }
        self.absorb(body, exceptional)
    }

    fn finally(&mut self, finally: u32, before: SpanId, after: SpanId) -> SpanId {
        let ret = self.spans[after].ret;
        if self.spans[after].targets.contains(&ret)
            && let Some(abrupt) = self.spans[before].my_finally
        {
            let abrupt_finally = self.absorb(abrupt, Some(before));
            self.visit(finally, abrupt_finally);
            self.spans[before].my_finally = None;
            self.abrupt_by_throw(abrupt_finally, false);
        }
        let after = self.visit(finally, after);
        for target in self.spans[after].targets.clone() {
            self.absorb(target, Some(after));
        }
        after
    }
}
