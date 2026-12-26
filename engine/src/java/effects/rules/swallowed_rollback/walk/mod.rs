//! The walk from each place that opens a transaction through everything that runs inside it, looking for a call in
//! a `try` that marks it.
mod graph;

use super::after::effects::{Changed, Key, keys};
use super::after::follow;
use super::after::values::Value;
use super::facts::Facts;
use super::failures::raised::Raised;
use super::tx::attributes::Proxy;
use super::tx::managers::Manager;
use super::tx::targets;
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::descriptor;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::index::{ACC_BRIDGE, ACC_SYNTHETIC};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::report::Report;
use graph::{Edge, Find, Graph, Place, Step};
use std::collections::HashSet;
use std::rc::Rc;

const DEPTH: usize = 6;
/// Spring calls these on the object itself, before there is a proxy or after it.
const LIFECYCLE: &[&str] = &[
    "Ljakarta/annotation/PostConstruct;",
    "Ljavax/annotation/PostConstruct;",
    "Ljakarta/annotation/PreDestroy;",
    "Ljavax/annotation/PreDestroy;",
];
const CALLBACKS: &[(&str, &str)] = &[
    (
        "org/springframework/beans/factory/InitializingBean",
        "afterPropertiesSet",
    ),
    ("org/springframework/beans/factory/DisposableBean", "destroy"),
];

struct Transaction {
    scope: String,
    opener: String,
}

struct Visit<'t> {
    transaction: &'t Transaction,
    steps: Vec<Step>,
    seen: HashSet<(usize, usize, Place)>,
}

pub struct Walk<'a> {
    facts: Rc<Facts<'a>>,
    raised: Raised<'a>,
    graph: Graph,
    report: &'a mut Report,
    /// The handlers already reported, by method, handler and the method of the call.
    told: HashSet<(usize, usize, usize)>,
}

/// The values of the caller that the callee sees under the keys of its own.
fn outward(program: &Program, step: &Step, inner: &HashSet<Key>) -> HashSet<Key> {
    let callee = &step.callee;
    let fixed = callee.def().access & ACC_STATIC != 0;
    let count = descriptor::argument_count(&callee.def().desc);
    let operands = step.caller.operands(step.values);
    let mut found = HashSet::new();
    for key in inner {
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
                found.extend(keys(program, &step.caller, value));
            }
            Key::Node(_) => {}
        }
    }
    found
}

fn by_spring(program: &Program, flow: &MethodFlow) -> bool {
    let def = flow.def();
    let below = |kind: &str| program.index.is_subtype(flow.owner_name(), kind);
    let callback = |(kind, name): &(&str, &str)| *def.name == **name && below(kind);
    def.any_annotation(LIFECYCLE).is_some() || CALLBACKS.iter().any(callback)
}

impl<'a> Walk<'a> {
    pub fn new(program: &'a Program, report: &'a mut Report) -> Walk<'a> {
        let facts = Rc::new(Facts::new(program));
        Walk {
            raised: Raised::new(facts.clone()),
            facts,
            graph: Graph::default(),
            report,
            told: HashSet::new(),
        }
    }

    pub fn run(&mut self) {
        let program = self.facts.program;
        let flows = program.summarised();
        for flow in flows.iter() {
            let def = flow.def();
            if def.access & (ACC_SYNTHETIC | ACC_BRIDGE) != 0 {
                continue;
            }
            let proxy = self.facts.proxy(flow.owner_name(), &def.name, &def.desc);
            let opens = matches!(&proxy, Proxy::Transaction(one) if one.propagation.opens());
            if opens && !by_spring(program, flow) {
                let transaction = Transaction {
                    scope: "@Transactional".into(),
                    opener: flow.name().to_string(),
                };
                self.start(flow, &transaction, &self.facts.manager(&proxy), true);
            }
        }
        for flow in flows.iter() {
            for at in 0..flow.len() {
                let Some(call) = flow.call(at).filter(|call| targets::is_template(program, call)) else {
                    continue;
                };
                let template = self.facts.template(flow, at).filter(|one| one.propagation.opens());
                let Some(template) = template else { continue };
                let scope = summaries::label(&call.owner, &call.name, &call.desc);
                let transaction = Transaction {
                    scope,
                    opener: flow.name().to_string(),
                };
                for made in program.lambdas(flow).iter().filter(|made| made.consumer == Some(at)) {
                    made.bodies
                        .iter()
                        .for_each(|body| self.start(body, &transaction, &template.manager, false));
                }
            }
        }
    }

    fn start(&mut self, flow: &Rc<MethodFlow>, transaction: &Transaction, manager: &Manager, annotated: bool) {
        if *manager == Manager::Unknown || targets::by_hand(self.facts.program, flow) {
            return;
        }
        let place = self.graph.enter(&mut self.raised, flow, manager);
        if self.graph.inside(&place).is_none() || (annotated && self.raised.only_itself(flow)) {
            return;
        }
        let mut visit = Visit {
            transaction,
            steps: Vec::new(),
            seen: HashSet::new(),
        };
        self.visit(&place, &mut visit);
    }

    fn visit(&mut self, place: &Place, visit: &mut Visit<'_>) {
        let Some(inside) = self.graph.inside(place) else { return };
        for find in &inside.finds {
            self.check(&inside.flow, find, visit);
        }
        if visit.steps.len() >= DEPTH {
            return;
        }
        for Edge { step, to, .. } in &inside.edges {
            if self.graph.inside(to).is_some() && visit.seen.insert((step.caller.id, step.after, to.clone())) {
                visit.steps.push(step.clone());
                self.visit(to, visit);
                visit.steps.pop();
            }
        }
    }

    /// Whether the callers go on once the helper with the handler has returned. What a function object returns goes
    /// to the method that runs it, so it is not known there.
    fn callers_go_on(&self, flow: &MethodFlow, find: &Find, visit: &Visit<'_>) -> bool {
        let follower = &self.raised.follower;
        let mut returned = find.swallowed.returns.clone();
        let mut changed = follower.changed(flow, &find.swallowed);
        for step in visit.steps.iter().rev() {
            let program = self.facts.program;
            changed = Changed {
                keys: outward(program, step, &changed.keys),
                fields: outward(program, step, &changed.fields),
            };
            let mut next: Vec<Value> = Vec::new();
            for value in returned {
                let value = if step.values == step.after {
                    value
                } else {
                    Value::Unknown
                };
                let ends = follower.after_call(&step.caller, step.after, value, changed.clone());
                next.extend(ends.returns);
            }
            next.sort_unstable_by_key(|value| format!("{value:?}"));
            next.dedup();
            if next.is_empty() {
                return false;
            }
            returned = next;
        }
        true
    }

    fn check(&mut self, flow: &Rc<MethodFlow>, find: &Find, visit: &Visit<'_>) {
        let position = find.swallowed.position;
        let (place, node) = find.exc.at.clone().unwrap_or_else(|| (flow.clone(), find.at));
        let told = (flow.id, follow::handler(flow, position), place.id);
        if self.told.contains(&told) || !self.callers_go_on(flow, find, visit) {
            return;
        }
        self.told.insert(told);
        let path: Vec<String> = find.exc.marked.as_deref().cloned().unwrap_or_default();
        let detail = format!("{}|{}", flow.name(), path.join(">"));
        let extra = vec![
            ("scope", visit.transaction.scope.clone().into()),
            ("transaction", visit.transaction.opener.clone().into()),
            ("path", path.into()),
            ("caught", follow::caught(flow, position).into()),
        ];
        self.report.add(super::RULE, &place, node, detail, extra);
    }
}
