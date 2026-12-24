//! The walk from each place that opens a transaction through everything that runs inside it, looking for a call in
//! a `try` that marks it.
use super::constants::{self, Fixed};
use super::failures::raised::{Bound, Raised};
use super::handlers::{self, Exc};
use super::leaks::{self, Effects, Key};
use super::tx::attributes::{self, Propagation};
use super::tx::targets::{self, Work};
use super::tx::transactions;
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::descriptor;
use crate::java::effects::classes::index::{ACC_BRIDGE, ACC_SYNTHETIC};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::report::Report;
use std::collections::HashSet;
use std::rc::Rc;

const DEPTH: usize = 6;

struct Transaction {
    scope: String,
    opener: String,
    manager: String,
}

/// How the walk got into a method: the node whose operands are its parameters and the call to go on after.
#[derive(Clone)]
struct Step {
    caller: Rc<MethodFlow>,
    values: usize,
    after: usize,
    callee: Rc<MethodFlow>,
}

struct Visit<'t> {
    transaction: &'t Transaction,
    steps: Vec<Step>,
    seen: HashSet<(usize, usize, usize, Fixed)>,
}

pub struct Walk<'a> {
    program: &'a Program,
    raised: Raised<'a>,
    report: &'a mut Report,
    /// The handlers already reported, by method, handler and the method of the call.
    told: HashSet<(usize, usize, usize)>,
}

/// The values of the caller that the callee sees under the keys of its own.
fn outward(step: &Step, keys: &HashSet<Key>) -> HashSet<Key> {
    let callee = &step.callee;
    let fixed = callee.def().access & ACC_STATIC != 0;
    let count = descriptor::argument_count(&callee.def().desc);
    let operands = step.caller.operands(step.values);
    let mut found = HashSet::new();
    for key in keys {
        match key {
            Key::Field(name) => {
                found.insert(Key::Field(name.clone()));
            }
            Key::Parameter(slot) => {
                let parameter = (0..count).find(|at| callee.parameter_slot(*at) == *slot);
                let position = match parameter {
                    Some(at) => Some(at + usize::from(!fixed)),
                    None => (!fixed && *slot == 0).then_some(0),
                };
                let value = position.and_then(|at| operands.get(at).copied());
                found.extend(leaks::keys(&step.caller, value));
            }
            Key::Node(_) => {}
        }
    }
    found
}

impl<'a> Walk<'a> {
    pub fn new(program: &'a Program, _kinds: &summaries::Summaries, report: &'a mut Report) -> Walk<'a> {
        Walk { program, raised: Raised::new(program), report, told: HashSet::new() }
    }

    pub fn run(&mut self) {
        let flows = self.program.summarised();
        for flow in &flows {
            let def = flow.def();
            if def.access & (ACC_SYNTHETIC | ACC_BRIDGE) != 0 {
                continue;
            }
            let found = attributes::attribute(self.program, flow.owner_name(), &def.name, &def.desc);
            let Some(found) = found.filter(|one| one.propagation.opens()) else { continue };
            let manager = self.raised.manager(&found.manager);
            let transaction = Transaction { scope: "@Transactional".into(), opener: flow.name.clone(), manager };
            self.start(flow, &transaction);
        }
        for flow in &flows {
            for made in self.program.lambdas(flow).iter() {
                let Some((at, call)) = made.consumer.and_then(|at| Some((at, flow.call(at)?))) else { continue };
                if !targets::is_template(self.program, call) {
                    continue;
                }
                let suspended = [Propagation::NotSupported, Propagation::Never, Propagation::Supports];
                if transactions::template(self.program, flow, at).is_some_and(|one| suspended.contains(&one)) {
                    continue;
                }
                let scope = summaries::label(&call.owner, &call.name, &call.desc);
                let transaction = Transaction { scope, opener: flow.name.clone(), manager: String::new() };
                for body in &made.bodies {
                    self.start(body, &transaction);
                }
            }
        }
    }

    fn start(&mut self, flow: &Rc<MethodFlow>, transaction: &Transaction) {
        let mut visit = Visit { transaction, steps: Vec::new(), seen: HashSet::new() };
        self.visit(flow, &Bound::default(), &mut visit);
    }

    fn visit(&mut self, flow: &Rc<MethodFlow>, bound: &Bound, visit: &mut Visit<'_>) {
        if !flow.analyzed() {
            return;
        }
        let live = constants::live(flow, &bound.fixed);
        for at in (0..flow.len()).filter(|at| live[*at]) {
            if flow.call(at).is_none() {
                continue;
            }
            if handlers::covered(flow, at) {
                self.check(flow, at, bound, visit);
            }
            if visit.steps.len() < DEPTH {
                self.descend(flow, at, bound, visit);
            }
        }
    }

    fn enter(&mut self, step: Step, bound: &Bound, visit: &mut Visit<'_>) {
        if !visit.seen.insert((step.callee.id, step.caller.id, step.after, bound.fixed.clone())) {
            return;
        }
        let callee = step.callee.clone();
        visit.steps.push(step);
        self.visit(&callee, bound, visit);
        visit.steps.pop();
    }

    /// Goes into what the call runs inside the same transaction.
    fn descend(&mut self, flow: &Rc<MethodFlow>, at: usize, outer: &Bound, visit: &mut Visit<'_>) {
        let Some(call) = flow.call(at).cloned() else { return };
        if targets::is_template(self.program, &call) {
            return;
        }
        for (_, work) in targets::run_here(self.program, flow, at) {
            let step = Step { caller: flow.clone(), values: work.made, after: at, callee: work.body.clone() };
            if work.proxied.is_none() {
                self.enter(step, &Bound::default(), visit);
            }
        }
        let handed = targets::handed_over(self.program, flow, at);
        let proxied = !targets::direct(flow, at) && self.raised.proxied(flow, at);
        for body in targets::candidates(self.program, flow, at, &call) {
            let def = body.def();
            let proxy = attributes::attribute(self.program, body.owner_name(), &call.name, &call.desc);
            let proxy = proxy.filter(|_| proxied);
            let joins = proxy.as_ref().is_none_or(|one| {
                one.propagation.joins() && self.raised.manager(&one.manager) == visit.transaction.manager
            });
            if !joins || targets::asynchronous(self.program, &body) || def.name != call.name {
                continue;
            }
            let works = targets::bind(&body, &handed);
            let bound = Bound { works, fixed: constants::passed(flow, at, &body, &outer.fixed) };
            for (slot, work) in &bound.works {
                self.run_inside(flow, at, &body, *slot, work, visit);
            }
            if proxy.is_none_or(|one| !one.propagation.opens()) {
                let step = Step { caller: flow.clone(), values: at, after: at, callee: body.clone() };
                self.enter(step, &bound, visit);
            }
        }
    }

    /// Goes into a function object that the method it is handed to calls.
    fn run_inside(
        &mut self,
        flow: &Rc<MethodFlow>,
        at: usize,
        taker: &MethodFlow,
        slot: u32,
        work: &Work,
        visit: &mut Visit<'_>,
    ) {
        let origins = crate::java::effects::flow::origins::Origins::new(taker);
        let calls = |node: usize| {
            taker.call(node).is_some() && origins.identity(taker.receiver(node)).parameters.contains(slot)
        };
        if work.proxied.is_none() && taker.analyzed() && (0..taker.len()).any(calls) {
            let step = Step { caller: flow.clone(), values: work.made, after: at, callee: work.body.clone() };
            self.enter(step, &Bound::default(), visit);
        }
    }

    /// Whether the callers go on once the helper with the handler has returned.
    fn callers_go_on(&self, flow: &MethodFlow, handler: usize, visit: &Visit<'_>) -> bool {
        let mut keys = Effects::of_handler(flow, handler).keys;
        visit.steps.iter().rev().all(|step| {
            keys = outward(step, &keys);
            let effects = Effects::new(&step.caller, Some(step.after), keys.clone());
            leaks::search(self.program, &step.caller, step.after + 1, &effects).returns
        })
    }

    fn check(&mut self, flow: &Rc<MethodFlow>, at: usize, bound: &Bound, visit: &mut Visit<'_>) {
        let mut best: Option<(usize, Exc)> = None;
        for exc in self.raised.call(flow, at, bound, &visit.transaction.manager) {
            if exc.marked.is_none() {
                continue;
            }
            let goes_on = handlers::follow(self.program, flow, at, &exc).goes_on;
            if let Some(position) = goes_on.first().copied()
                && best.as_ref().is_none_or(|(known, _)| position < *known)
            {
                best = Some((position, exc));
            }
        }
        let Some((position, exc)) = best else { return };
        let handler = handlers::handler(flow, position);
        let (place, node) = exc.at.clone().unwrap_or_else(|| (flow.clone(), at));
        if !self.callers_go_on(flow, handler, visit) || !self.told.insert((flow.id, handler, place.id)) {
            return;
        }
        let path: Vec<String> = exc.marked.as_deref().cloned().unwrap_or_default();
        let detail = format!("{}|{}", flow.name, path.join(">"));
        let extra = vec![
            ("scope", visit.transaction.scope.clone().into()),
            ("transaction", visit.transaction.opener.clone().into()),
            ("path", path.into()),
            ("caught", handlers::caught(flow, position).into()),
        ];
        self.report.add(super::RULE, &place, node, detail, extra);
    }
}
