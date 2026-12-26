//! `state/Summaries.java` and `Reach.java`: for each method and argument, the state an argument's data ends up in
//! (`sinks`) and the arguments it is kept in (`retains`), settled over the call graph (each method at most 64 times);
//! `reach` then follows one source through a method with the settled summaries of its callees.
use super::flow::{ARG, Call, FIELD, HELD, Id, Ids, MethodFlow, NEW, SELF, SINGLETON, STATIC, Target, id};
use super::flows::Flows;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;

const VISITS: usize = 64;

/// `Reach.Sink`: a field of a class that request data reaches, and whether it is reached through the receiver.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sink {
    pub owner: String,
    pub field: String,
    pub op: String,
    pub on_receiver: bool,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Reach {
    pub sinks: BTreeSet<Sink>,
    pub retains: BTreeSet<usize>,
}

pub struct Summaries<'s, 'a> {
    flows: &'s [Rc<MethodFlow>],
    by_key: HashMap<String, usize>,
    analysed: &'s Flows<'a>,
    summaries: HashMap<usize, HashMap<usize, Reach>>,
    targets: RefCell<HashMap<Target, Rc<Vec<usize>>>>,
}

/// What request data reaches inside one method: the values and objects that carry it, and the lambdas fed with it.
struct Live {
    ids: HashSet<Id>,
    fed: BTreeSet<String>,
}

impl Live {
    fn hits(&self, values: &Ids) -> bool {
        values.iter().any(|value| self.ids.contains(value))
    }

    fn add_created(&mut self, targets: &Ids) -> bool {
        let mut changed = false;
        for target in targets.iter().filter(|target| target.starts_with(NEW)) {
            changed |= self.ids.insert(target.clone());
        }
        changed
    }

    fn feed(&mut self, method: &MethodFlow, lambdas: &Ids) -> bool {
        let mut changed = false;
        for made in lambdas.iter().filter(|made| method.lambdas.contains_key(&***made)) {
            changed |= self.fed.insert(made.to_string());
        }
        changed
    }
}

/// The places request data ends up in, seen from one method.
struct Reached<'m> {
    method: &'m MethodFlow,
    reach: Reach,
}

fn local_receiver(call: &Call) -> bool {
    call.alias
        .first()
        .is_some_and(|receiver| !receiver.is_empty() && receiver.iter().all(|found| found.starts_with(NEW)))
}

impl<'s, 'a> Summaries<'s, 'a> {
    pub fn new(flows: &'s [Rc<MethodFlow>], analysed: &'s Flows<'a>) -> Self {
        let by_key = flows
            .iter()
            .enumerate()
            .map(|(index, flow)| (flow.key(), index))
            .collect();
        let mut summaries = Summaries {
            flows,
            by_key,
            analysed,
            summaries: HashMap::new(),
            targets: RefCell::default(),
        };
        summaries.settle();
        summaries
    }

    pub fn reach(&self, method: &MethodFlow, initial: Id) -> Reach {
        let mut live = Live {
            ids: HashSet::from([initial]),
            fed: BTreeSet::new(),
        };
        while self.spread(method, &mut live) {}
        let mut into = Reached {
            method,
            reach: Reach::default(),
        };
        for store in method.stores.values().filter(|store| live.hits(&store.values)) {
            let keyed = live.hits(&store.keys);
            let targets = store.targets.iter();
            for target in targets.filter(|target| keyed || !target.starts_with(SINGLETON)) {
                self.classify(target, &store.op, &mut into);
            }
        }
        for call in method.all_calls() {
            for index in (0..call.taint.len()).filter(|index| live.hits(&call.taint[*index])) {
                self.apply(call, index, &mut into);
            }
        }
        for lambda in live.fed.iter().map(|made| &method.lambdas[made]) {
            for index in lambda.taint.len()..self.arguments(lambda) {
                self.apply(lambda, index, &mut into);
            }
        }
        into.reach
    }

    fn settle(&mut self) {
        let callers = self.callers();
        let mut pending: VecDeque<usize> = (0..self.flows.len()).collect();
        let mut queued: HashSet<usize> = pending.iter().copied().collect();
        let mut visits: HashMap<usize, usize> = HashMap::new();
        while let Some(method) = pending.pop_front() {
            queued.remove(&method);
            let count = visits.entry(method).or_default();
            *count += 1;
            if *count <= VISITS && self.summarize(method) {
                let waiting = callers.get(&method).into_iter().flatten();
                pending.extend(waiting.filter(|caller| queued.insert(**caller)));
            }
        }
    }

    fn callers(&self) -> HashMap<usize, BTreeSet<usize>> {
        let mut callers: HashMap<usize, BTreeSet<usize>> = HashMap::new();
        for (index, method) in self.flows.iter().enumerate() {
            for target in method.all_calls().flat_map(|call| self.targets_of(call).to_vec()) {
                callers.entry(target).or_default().insert(index);
            }
        }
        callers
    }

    fn summarize(&mut self, index: usize) -> bool {
        let flows = self.flows;
        let method = &flows[index];
        let mut changed = false;
        for argument in 0..method.arguments {
            let reach = self.reach(method, id(format!("{ARG}{argument}")));
            let summary = self.summaries.entry(index).or_default();
            if summary.get(&argument) != Some(&reach) {
                summary.insert(argument, reach);
                changed = true;
            }
        }
        changed
    }

    fn spread(&self, method: &MethodFlow, live: &mut Live) -> bool {
        let mut changed = false;
        for store in method.stores.values() {
            changed |= live.hits(&store.values) && live.add_created(&store.targets);
        }
        for call in method.all_calls() {
            for index in 0..call.taint.len() {
                changed |= live.hits(&call.taint[index]) && self.spread_argument(call, index, live);
            }
        }
        for feed in method.feeds.values() {
            changed |= live.hits(&feed.values) && live.feed(method, &feed.lambdas);
        }
        changed
    }

    fn spread_argument(&self, call: &Call, index: usize, live: &mut Live) -> bool {
        let mut changed = false;
        let callee = self.summary_of(call, index);
        for kept_in in callee.retains.iter().filter_map(|retainer| call.alias.get(*retainer)) {
            changed |= live.add_created(kept_in);
        }
        if local_receiver(call) && callee.sinks.iter().any(|found| found.on_receiver) {
            changed |= live.add_created(&call.alias[0]);
        }
        changed
    }

    fn apply(&self, call: &Call, index: usize, into: &mut Reached) {
        let callee = self.summary_of(call, index);
        let local = local_receiver(call);
        let on_self = call.alias.first().is_some_and(|receiver| receiver.contains(SELF));
        for found in callee.sinks.iter().filter(|found| !(found.on_receiver && local)) {
            into.reach.sinks.insert(Sink {
                on_receiver: found.on_receiver && on_self,
                ..found.clone()
            });
        }
        let instance = self.targets_of(call).iter().any(|target| self.flows[*target].instance);
        for retainer in callee.retains {
            let receiver = instance && retainer == 0;
            let targets = call.alias.get(retainer).into_iter().flatten();
            for target in
                targets.filter(|target| !(receiver && target.starts_with(STATIC)) && !target.starts_with(SINGLETON))
            {
                self.classify(target, &call.target.name, into);
            }
        }
    }

    fn classify(&self, target: &str, op: &str, into: &mut Reached) {
        let (method, reach) = (into.method, &mut into.reach);
        let sets_up = method.sets_up.get();
        if let Some(held) = target.strip_prefix(HELD)
            && !sets_up
        {
            let (owner, field) = held.split_once('#').unwrap_or((held, ""));
            if self.analysed.is_stateful(owner) {
                reach.sinks.insert(Sink {
                    owner: owner.to_string(),
                    field: field.to_string(),
                    op: op.to_string(),
                    on_receiver: false,
                });
            }
            return;
        }
        let sink = |field: &str, on_receiver: bool| Sink {
            owner: method.owner.clone(),
            field: field.to_string(),
            op: op.to_string(),
            on_receiver,
        };
        if let Some(argument) = target.strip_prefix(ARG) {
            if let Ok(argument) = argument.parse() {
                reach.retains.insert(argument);
            }
        } else if let Some(field) = target.strip_prefix(FIELD) {
            if method.holds_state.get() && !sets_up {
                reach.sinks.insert(sink(field, method.instance));
            } else if !method.holds_state.get() && method.instance {
                reach.retains.insert(0);
            }
        } else if let Some(field) = target
            .strip_prefix(STATIC)
            .or_else(|| target.strip_prefix(SINGLETON))
            .filter(|_| method.name != "<clinit>")
        {
            reach.sinks.insert(sink(field, false));
        }
    }

    fn arguments(&self, call: &Call) -> usize {
        self.targets_of(call)
            .iter()
            .map(|target| self.flows[*target].arguments)
            .max()
            .unwrap_or(0)
    }

    fn summary_of(&self, call: &Call, index: usize) -> Reach {
        let mut merged = Reach::default();
        for target in self.targets_of(call).iter() {
            if let Some(reach) = self.summaries.get(target).and_then(|summary| summary.get(&index)) {
                merged.sinks.extend(reach.sinks.iter().cloned());
                merged.retains.extend(reach.retains.iter().copied());
            }
        }
        merged
    }

    fn targets_of(&self, call: &Call) -> Rc<Vec<usize>> {
        if let Some(found) = self.targets.borrow().get(&call.target) {
            return found.clone();
        }
        let found = Rc::new(
            self.analysed
                .versions(&call.target, &|key, _| self.by_key.get(key).copied()),
        );
        self.targets.borrow_mut().insert(call.target.clone(), found.clone());
        found
    }
}
