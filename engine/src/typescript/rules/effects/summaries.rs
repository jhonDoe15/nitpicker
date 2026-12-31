//! `typedCallEffects`: the effects of a call, following the project's functions it calls up to three calls
//! deep. A function's summary at budget `b` is what its own calls do plus, for calls of other functions, what
//! all of those functions have in common at budget `b - 1`, each path prefixed with the call's label.
use super::callees::calls::{Resolved, resolve_call};
use super::callees::declarations::{callee_declaration, function_like};
use super::callees::implementations::Implementations;
use super::callees::test_sources::TestSources;
use super::flow::{is_class_like, is_function_like, runs_with_caller};
use super::tags::Effects;
use super::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const MAX_HOPS: usize = 3;

/// The effects of functions by the function's handle and the calls left to follow.
type Known = HashMap<(String, usize), Arc<Effects>>;

/// The summaries of all sessions, by the listing of test sources they rest on. A summary names functions and labels
/// but no type, and follows from the program alone.
#[derive(Default)]
struct Shared(Mutex<HashMap<Option<String>, Known>>);

impl Shared {
    fn known(&self) -> MutexGuard<'_, HashMap<Option<String>, Known>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Default)]
pub struct State {
    implementations: Implementations,
    tests: Option<Rc<TestSources>>,
    descriptors: HashMap<String, Rc<Vec<Resolved>>>,
    summaries: Known,
    shared: Option<Arc<Shared>>,
    calls: HashMap<String, Rc<Effects>>,
}

fn descends(node: &At) -> bool {
    if is_class_like(node.kind()) {
        return false;
    }
    !is_function_like(node.kind()) || runs_with_caller(node)
}

/// `callsIn`: the calls of a body in breadth-first order, nested functions that run later left out.
fn calls_in(root: &At) -> Vec<At> {
    let mut pending = vec![root.clone()];
    let mut at = 0;
    while at < pending.len() {
        let node = pending[at].clone();
        at += 1;
        pending.extend(node.children().into_iter().filter(descends));
    }
    pending
        .into_iter()
        .filter(|node| matches!(node.kind(), k::CALL_EXPRESSION | k::TAGGED_TEMPLATE_EXPRESSION))
        .collect()
}

fn prefixed(label: &str, effects: &Effects) -> Effects {
    effects
        .iter()
        .map(|(tag, path)| {
            (
                *tag,
                std::iter::once(label.to_string()).chain(path.iter().cloned()).collect(),
            )
        })
        .collect()
}

/// `referencedFunction`: the function with a body that a reference names.
pub fn referenced_function(types: &mut Types, node: &At) -> Option<At> {
    callee_declaration(types, node).and_then(|declaration| function_like(&declaration))
}

impl State {
    /// The run's test sources, from the first file that names the listing: a file whose settings name
    /// none leaves the next file free to name it.
    pub fn with_tests(&mut self, path: Option<&str>) -> Option<Rc<TestSources>> {
        if self.tests.is_none()
            && let Some(path) = path
        {
            self.tests = Some(Rc::new(TestSources::at(path)));
        }
        self.tests.clone()
    }

    /// What stays for the next file when a question of this one was refused: the implementations
    /// that were found without a refusal and the test sources; the summaries may rest on the refused answer.
    pub fn after_refusal(self) -> State {
        State {
            implementations: self.implementations,
            tests: self.tests,
            shared: self.shared,
            ..State::default()
        }
    }

    fn resolve(&mut self, types: &mut Types, call: &At) -> Option<Resolved> {
        let tests = self.tests.clone().unwrap_or_default();
        resolve_call(types, &mut self.implementations, &tests, call)
    }

    fn descriptors(&mut self, types: &mut Types, function: &str) -> Rc<Vec<Resolved>> {
        if let Some(known) = self.descriptors.get(function) {
            return Rc::clone(known);
        }
        let body = At::of(types, function).and_then(|function| function.child("body"));
        let found: Vec<Resolved> = body
            .map_or_default(|body| calls_in(&body))
            .iter()
            .filter_map(|call| self.resolve(types, call))
            .collect();
        let found = Rc::new(found);
        self.descriptors.insert(function.to_string(), Rc::clone(&found));
        found
    }

    /// `combined`: a call's own effects, or what every function it may run has in common.
    fn combined(&mut self, types: &mut Types, descriptor: &Resolved, budget: Option<usize>) -> Effects {
        if let Some(effects) = &descriptor.effects {
            return effects.clone();
        }
        let targets = descriptor.targets.clone().unwrap_or_default();
        let summaries: Vec<Arc<Effects>> = targets
            .iter()
            .map(|target| budget.map_or_else(|| Arc::new(Vec::new()), |budget| self.summary(types, target, budget)))
            .collect();
        let Some((first, others)) = summaries.split_first() else {
            return Vec::new();
        };
        let common: Effects = first
            .iter()
            .filter(|(tag, _)| others.iter().all(|other| other.iter().any(|(each, _)| each == tag)))
            .cloned()
            .collect();
        prefixed(&descriptor.view.label, &common)
    }

    fn summary(&mut self, types: &mut Types, function: &str, budget: usize) -> Arc<Effects> {
        let key = (function.to_string(), budget);
        if let Some(known) = self.summaries.get(&key) {
            return Arc::clone(known);
        }
        let shared = self.shared.take();
        let shared = shared.unwrap_or_else(|| types.common(0, |_| Shared::default()));
        self.shared = Some(Arc::clone(&shared));
        let listing = self.tests.as_ref().and_then(|tests| tests.path.clone());
        let known = shared.known().get(&listing).and_then(|known| known.get(&key).cloned());
        if let Some(known) = known {
            self.summaries.insert(key, Arc::clone(&known));
            return known;
        }
        let mut effects: Effects = if budget == 0 {
            Vec::new()
        } else {
            self.summary(types, function, budget - 1).as_ref().clone()
        };
        let descriptors = self.descriptors(types, function);
        for descriptor in descriptors
            .iter()
            .filter(|descriptor| !descriptor.guessed && (budget > 0 || descriptor.targets.is_none()))
        {
            for (tag, path) in self.combined(types, descriptor, budget.checked_sub(1)) {
                if !effects.iter().any(|(each, _)| *each == tag) {
                    effects.push((tag, path));
                }
            }
        }
        let effects = Arc::new(effects);
        self.summaries.insert(key.clone(), Arc::clone(&effects));
        if types.refused.is_none() {
            let mut shared = shared.known();
            shared.entry(listing).or_default().insert(key, Arc::clone(&effects));
        }
        effects
    }

    /// The effects of a call of the compiler's tree, kept for the run.
    pub fn call_effects(&mut self, types: &mut Types, call: &At) -> Rc<Effects> {
        let key = call.handle();
        if let Some(known) = self.calls.get(&key) {
            return Rc::clone(known);
        }
        let found = match self.resolve(types, call) {
            Some(descriptor) => self.combined(types, &descriptor, Some(MAX_HOPS)),
            None => Vec::new(),
        };
        let found = Rc::new(found);
        self.calls.insert(key, Rc::clone(&found));
        found
    }

    /// `typedReferenceEffects`: what calling the function a reference names does, each path starting with
    /// `<text>()`; nothing when the reference names no function with a body.
    pub fn reference_effects(&mut self, types: &mut Types, node: &At, text: &str) -> Effects {
        let Some(function) = referenced_function(types, node) else {
            return Vec::new();
        };
        let summary = self.summary(types, &function.handle(), MAX_HOPS);
        prefixed(&format!("{text}()"), &summary)
    }

    /// The functions a call runs, or the one a reference names.
    fn called_functions(&mut self, types: &mut Types, node: &At) -> Vec<String> {
        if matches!(node.kind(), k::CALL_EXPRESSION | k::TAGGED_TEMPLATE_EXPRESSION) {
            return self
                .resolve(types, node)
                .and_then(|resolved| resolved.targets)
                .unwrap_or_default();
        }
        let function = callee_declaration(types, node).and_then(|declaration| function_like(&declaration));
        function.map(|function| function.handle()).into_iter().collect()
    }

    /// `methodsReached`: whether a function that `node` runs, or one it calls in turn, calls one of the methods.
    pub fn reaches_method(&mut self, types: &mut Types, node: &At, methods: &[&str]) -> bool {
        let mut reached: Vec<(String, usize)> = self
            .called_functions(types, node)
            .into_iter()
            .map(|function| (function, 0))
            .collect();
        let mut at = 0;
        while at < reached.len() {
            let (function, level) = reached[at].clone();
            at += 1;
            for descriptor in self.descriptors(types, &function).iter() {
                if descriptor
                    .view
                    .method
                    .as_deref()
                    .is_some_and(|method| methods.contains(&method))
                {
                    return true;
                }
                for target in descriptor.targets.iter().flatten().filter(|_| level < MAX_HOPS) {
                    if !reached.iter().any(|(known, _)| known == target) {
                        reached.push((target.clone(), level + 1));
                    }
                }
            }
        }
        false
    }
}
