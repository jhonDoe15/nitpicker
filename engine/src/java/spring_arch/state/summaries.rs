//! `state/Summaries.java` and `Reach.java`: for each method and argument, the state an argument's data ends up in
//! (`sinks`) and the arguments it is kept in (`retains`), settled over the call graph (each method at most 64 times);
//! `reach` then follows one source through a method with the settled summaries of its callees.
use super::flow::{ARG, Call, FIELD, HELD, Id, Ids, MethodFlow, NEW, SELF, SINGLETON, STATIC, id};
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
    targets: RefCell<HashMap<String, Rc<Vec<usize>>>>,
}

fn hits(values: &Ids, live: &HashSet<Id>) -> bool {
    values.iter().any(|value| live.contains(value))
}

fn add_created(targets: &Ids, live: &mut HashSet<Id>) -> bool {
    let mut changed = false;
    for target in targets.iter().filter(|target| target.starts_with(NEW)) {
        changed |= live.insert(target.clone());
    }
    changed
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
        let mut live = HashSet::from([initial]);
        let mut fed = BTreeSet::new();
        while self.spread(method, &mut live, &mut fed) {}
        let mut reach = Reach::default();
        for store in method.stores.values() {
            if hits(&store.values, &live) {
                let keyed = hits(&store.keys, &live);
                for target in store
                    .targets
                    .iter()
                    .filter(|target| keyed || !target.starts_with(SINGLETON))
                {
                    self.classify(method, target, &store.op, &mut reach);
                }
            }
        }
        for call in method.all_calls() {
            for index in 0..call.taint.len() {
                if hits(&call.taint[index], &live) {
                    self.apply(method, call, index, &mut reach);
                }
            }
        }
        for made in &fed {
            let lambda = &method.lambdas[made];
            for index in lambda.taint.len()..self.arguments(lambda) {
                self.apply(method, lambda, index, &mut reach);
            }
        }
        reach
    }

    fn settle(&mut self) {
        let mut callers: HashMap<usize, BTreeSet<usize>> = HashMap::new();
        for (index, method) in self.flows.iter().enumerate() {
            for call in method.all_calls() {
                for target in self.targets_of(call).iter() {
                    callers.entry(*target).or_default().insert(index);
                }
            }
        }
        let mut pending: VecDeque<usize> = (0..self.flows.len()).collect();
        let mut queued: HashSet<usize> = pending.iter().copied().collect();
        let mut visits: HashMap<usize, usize> = HashMap::new();
        while let Some(method) = pending.pop_front() {
            queued.remove(&method);
            let count = visits.entry(method).or_default();
            *count += 1;
            if *count <= VISITS && self.summarize(method) {
                for caller in callers.get(&method).into_iter().flatten() {
                    if queued.insert(*caller) {
                        pending.push_back(*caller);
                    }
                }
            }
        }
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

    fn spread(&self, method: &MethodFlow, live: &mut HashSet<Id>, fed: &mut BTreeSet<String>) -> bool {
        let mut changed = false;
        for store in method.stores.values() {
            if hits(&store.values, live) {
                changed |= add_created(&store.targets, live);
            }
        }
        for call in method.all_calls() {
            for index in 0..call.taint.len() {
                if hits(&call.taint[index], live) {
                    let callee = self.summary_of(call, index);
                    for retainer in &callee.retains {
                        changed |= *retainer < call.alias.len() && add_created(&call.alias[*retainer], live);
                    }
                    if local_receiver(call) && callee.sinks.iter().any(|found| found.on_receiver) {
                        changed |= add_created(&call.alias[0], live);
                    }
                }
            }
        }
        for feed in method.feeds.values() {
            if hits(&feed.values, live) {
                for made in &feed.lambdas {
                    changed |= method.lambdas.contains_key(&**made) && fed.insert(made.to_string());
                }
            }
        }
        changed
    }

    fn apply(&self, method: &MethodFlow, call: &Call, index: usize, reach: &mut Reach) {
        let callee = self.summary_of(call, index);
        let local = local_receiver(call);
        let on_self = call.alias.first().is_some_and(|receiver| receiver.contains(SELF));
        for found in &callee.sinks {
            if !found.on_receiver {
                reach.sinks.insert(found.clone());
            } else if !local {
                reach.sinks.insert(Sink {
                    on_receiver: on_self,
                    ..found.clone()
                });
            }
        }
        let instance = self.targets_of(call).iter().any(|target| self.flows[*target].instance);
        for retainer in &callee.retains {
            if let Some(targets) = call.alias.get(*retainer) {
                let receiver = instance && *retainer == 0;
                for target in targets
                    .iter()
                    .filter(|target| !(receiver && target.starts_with(STATIC)) && !target.starts_with(SINGLETON))
                {
                    self.classify(method, target, &call.name, reach);
                }
            }
        }
    }

    fn classify(&self, method: &MethodFlow, target: &str, op: &str, reach: &mut Reach) {
        let sets_up = method.sets_up.get();
        if let Some(held) = target.strip_prefix(HELD) {
            if !sets_up {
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
        let key = format!(
            "{}.{}{}{}",
            call.owner,
            call.name,
            call.desc,
            if call.dispatch { "*" } else { "" }
        );
        if let Some(found) = self.targets.borrow().get(&key) {
            return found.clone();
        }
        let found = Rc::new(self.resolve(call));
        self.targets.borrow_mut().insert(key, found.clone());
        found
    }

    fn resolve(&self, call: &Call) -> Vec<usize> {
        let mut found = Vec::new();
        let signature = format!(".{}{}", call.name, call.desc);
        let start = self.analysed.is_project_class(&call.owner);
        let mut current = start.then(|| call.owner.clone());
        while let Some(kind) = current {
            if let Some(declared) = self.by_key.get(&format!("{kind}{signature}")) {
                found.push(*declared);
                break;
            }
            current = self.analysed.superclass(&kind).cloned();
        }
        if call.dispatch && start {
            for subclass in self.analysed.subclasses(&call.owner) {
                if let Some(declared) = self.by_key.get(&format!("{subclass}{signature}")) {
                    if !found.contains(declared) {
                        found.push(*declared);
                    }
                }
            }
        }
        found
    }
}
