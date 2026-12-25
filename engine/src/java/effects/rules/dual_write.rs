//! `rules/DualWrite.java`: `DualWriteWithoutOutbox`, a method that writes rows and publishes a message, each on
//! its own, so that one can happen without the other; leaving out messages about rows that are only written
//! after the message is sent, from what the message's rows were read from.
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::{self, Origins};
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::walk::{Ctx, Visitor, Walker};
use crate::java::effects::kinds::imports::Which;
use crate::java::effects::kinds::summaries::{Call, Classifier, Sum, Summaries};
use crate::java::effects::kinds::table::DATABASE;
use crate::java::effects::report::Report;
use crate::java::effects::writes::events::{DEFERRED, Events, MESSAGE, WRITE};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

pub const RULE: &str = "DualWriteWithoutOutbox";

struct Effect {
    call: Call,
    kinds: Sum,
}

impl Effect {
    fn has(&self, kind: &str) -> bool {
        self.kinds.contains(kind)
    }

    fn publishes(&self) -> bool {
        self.has(MESSAGE) || self.has(DEFERRED)
    }

    fn path(&self, kind: &str) -> Vec<String> {
        self.kinds.get(kind).map(|path| (**path).clone()).unwrap_or_default()
    }
}

struct DualWrite<'a> {
    program: &'a Program,
    events: Rc<Events>,
    effects: Summaries,
    walker: Walker<'a>,
    /// For each function body, the method that makes it and the call that takes it.
    outers: OnceCell<HashMap<usize, (Rc<MethodFlow>, Option<usize>)>>,
}

struct Found<'r, 'a> {
    rule: &'r DualWrite<'a>,
    found: Vec<Effect>,
}

impl Visitor for Found<'_, '_> {
    fn visit(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>, _ctx: Ctx) {
        self.rule.add(
            &mut self.found,
            Call {
                flow: flow.clone(),
                index,
                target: call.clone(),
            },
        );
    }

    fn reference(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>, _ctx: Ctx) {
        self.rule.add(
            &mut self.found,
            Call {
                flow: flow.clone(),
                index,
                target: target.clone(),
            },
        );
    }
}

/// Gives back the summaries of the rows written and the messages sent.
pub fn run(program: &Program, report: &mut Report) -> Summaries {
    let events = Rc::new(Events::new(program));
    let classifier = events.clone();
    let direct: Classifier = Box::new(move |program, summaries, call| classifier.direct(program, summaries, call));
    let effects = Summaries::with(Which::Events, direct);
    let rule = DualWrite {
        program,
        events,
        effects,
        walker: Walker::new(program, false),
        outers: OnceCell::new(),
    };
    rule.effects.compute(program);
    for entry in program.entries().iter() {
        let mut visitor = Found {
            rule: &rule,
            found: Vec::new(),
        };
        rule.walker.walk(entry, Ctx::NONE, &mut visitor);
        rule.check(entry, &visitor.found, report);
    }
    rule.effects
}

impl DualWrite<'_> {
    fn add(&self, found: &mut Vec<Effect>, call: Call) {
        if *call.target.owner == *call.flow.owner_name() && self.program.anonymous(&call.target.owner) {
            return;
        }
        let mut kinds = self.effects.at(self.program, &call);
        if let Some(at) = kinds.0.iter().position(|(kind, _)| kind == MESSAGE) {
            let (_, message) = kinds.0.remove(at);
            let kind = if self.events.after_commit(self.program, &call.flow) {
                DEFERRED
            } else {
                MESSAGE
            };
            if !kinds.contains(kind) {
                kinds.0.push((kind.to_string(), message));
            }
        }
        if !kinds.0.is_empty() {
            found.push(Effect { call, kinds });
        }
    }

    fn check(&self, entry: &MethodFlow, found: &[Effect], report: &mut Report) {
        let single: Vec<&Effect> = found
            .iter()
            .filter(|effect| !(effect.has(WRITE) && effect.publishes()))
            .collect();
        let writes: Vec<&Effect> = single.iter().copied().filter(|effect| effect.has(WRITE)).collect();
        let published: Vec<&Effect> = single
            .iter()
            .copied()
            .filter(|effect| effect.publishes() && !self.relayed(effect, &writes))
            .collect();
        let (Some(write), Some(first)) = (writes.first(), published.first()) else {
            return;
        };
        let inline = published.iter().find(|effect| effect.has(MESSAGE));
        let message = inline.unwrap_or(first);
        let form = if inline.is_some() { MESSAGE } else { DEFERRED };
        let (written, sent) = (write.path(WRITE), message.path(form));
        let detail = format!("{}|{}|{}", entry.name(), written.join(">"), sent.join(">"));
        let extra = vec![
            ("form", if inline.is_some() { "inline" } else { "afterCommit" }.into()),
            ("write", written.into()),
            ("path", sent.into()),
        ];
        report.add(RULE, &message.call.flow, message.call.index, detail, extra);
    }

    /// Whether every write comes after the message in the same method and writes a row the message was read from.
    fn relayed(&self, published: &Effect, writes: &[&Effect]) -> bool {
        let rows = self.rows(&published.call.flow, published.call.index);
        if rows.is_empty() {
            return false;
        }
        writes.iter().all(|write| {
            let call = &write.call;
            let after = call.flow.id == published.call.flow.id && call.index > published.call.index;
            after && !self.rows(&call.flow, call.index).is_disjoint(&rows)
        })
    }

    /// The database reads a call's operands come from, by method and node.
    fn rows(&self, flow: &Rc<MethodFlow>, index: usize) -> HashSet<(usize, usize)> {
        let mut found = HashSet::new();
        if !flow.analyzed() || flow.call(index).is_none() {
            return found;
        }
        let origins = Origins::new(flow);
        for operand in flow.operands(index) {
            origins.depends_on(Some(operand), |source| {
                if self.read(flow, source) {
                    found.insert((flow.id, source));
                } else if self.element(flow, source) {
                    found.extend(self.outer_rows(flow));
                }
                false
            });
        }
        found
    }

    /// Whether the node loads the element parameter of a function body.
    fn element(&self, flow: &MethodFlow, index: usize) -> bool {
        let parameters = descriptor::argument_count(&flow.def().desc);
        let body = flow.def().name.contains("lambda$") || self.program.anonymous(flow.owner_name());
        parameters > 0
            && origins::is_load(flow, index)
            && flow.var(index) == Some(flow.parameter_slot(parameters - 1))
            && body
    }

    fn outer_rows(&self, body: &MethodFlow) -> HashSet<(usize, usize)> {
        let outers = self.outers.get_or_init(|| {
            let mut outers = HashMap::new();
            for flow in self.program.all().iter() {
                for lambda in self.program.lambdas(flow).iter() {
                    for inner in &lambda.bodies {
                        outers
                            .entry(inner.id)
                            .or_insert_with(|| (flow.clone(), lambda.consumer));
                    }
                }
            }
            outers
        });
        let Some((flow, Some(consumer))) = outers.get(&body.id) else {
            return HashSet::new();
        };
        if !flow.call(*consumer).is_some_and(|call| self.walker.iterating(call)) {
            return HashSet::new();
        }
        self.rows(flow, *consumer)
    }

    fn read(&self, flow: &Rc<MethodFlow>, index: usize) -> bool {
        let Some(call) = flow.call(index) else { return false };
        if self.program.kinds.direct(&call.owner, &call.name, &call.desc) != Some(DATABASE) {
            return false;
        }
        !self
            .effects
            .at(
                self.program,
                &Call {
                    flow: flow.clone(),
                    index,
                    target: call.clone(),
                },
            )
            .contains(WRITE)
    }
}
