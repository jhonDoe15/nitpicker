//! One way through a function: what it knows, what is missing for it, and whether it has answered.
use crate::typescript::rules::logic_terms::{Term, key};
use std::collections::{BTreeSet, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

const MOST_STATES: usize = 12;
const MOST_FACTS: usize = 64;

pub struct Fact {
    pub term: Term,
    pub id: u64,
    pub reads: HashSet<String>,
}

impl Fact {
    pub fn new(term: Term, reads: HashSet<String>) -> Rc<Fact> {
        let mut hasher = DefaultHasher::new();
        key(&term).hash(&mut hasher);
        Rc::new(Fact {
            id: hasher.finish(),
            term,
            reads,
        })
    }
}

/// `Handed`: another function got the response, so it may have answered.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum Stage {
    #[default]
    Open,
    Handed,
    Answered,
}

/// Whether a text reads `whole` or something below it: `req.user.id` is part of `req.user`.
pub fn is_part_of(text: &str, whole: &str) -> bool {
    text.strip_prefix(whole)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[', '(']))
}

#[derive(Clone, Default)]
pub struct State {
    pub facts: Vec<Rc<Fact>>,
    /// Names that hold nothing on this way, because the call that gives them failed.
    pub missing: BTreeSet<String>,
    /// The missing results of a callback that got an error.
    pub absent: BTreeSet<String>,
    pub stage: Stage,
}

impl State {
    pub fn is_answered(&self) -> bool {
        self.stage == Stage::Answered
    }

    pub fn learn(&mut self, fact: Rc<Fact>) {
        if self.facts.iter().any(|known| known.id == fact.id) {
            return;
        }
        if self.facts.len() == MOST_FACTS {
            self.facts.remove(0);
        }
        self.facts.push(fact);
    }

    /// Forgets what a write of these names and members may have changed.
    pub fn forget(&mut self, written: &HashSet<String>) {
        if written.is_empty() {
            return;
        }
        let changed = |read: &String| written.iter().any(|name| is_part_of(read, name));
        self.facts.retain(|fact| !fact.reads.iter().any(changed));
        self.missing.retain(|name| !changed(name));
        self.absent.retain(|name| !changed(name));
    }

    /// The facts as one number, whatever their order.
    fn mark(&self) -> u64 {
        self.facts.iter().fold(0, |mark, fact| mark ^ fact.id)
    }

    fn same(&self, other: &State) -> bool {
        self.stage == other.stage
            && self.missing == other.missing
            && self.facts.len() == other.facts.len()
            && self.mark() == other.mark()
    }

    /// What both ways know.
    fn common(mut self, other: &State) -> State {
        self.facts
            .retain(|fact| other.facts.iter().any(|known| known.id == fact.id));
        self.missing.retain(|name| other.missing.contains(name));
        self.absent.retain(|name| other.absent.contains(name));
        self
    }
}

/// The ways without repeats; too many ways are joined to one for each stage.
pub fn settled(states: Vec<State>) -> Vec<State> {
    let mut kept: Vec<State> = Vec::new();
    for state in states {
        if !kept.iter().any(|known| known.same(&state)) {
            kept.push(state);
        }
    }
    if kept.len() <= MOST_STATES {
        return kept;
    }
    let stages = [Stage::Open, Stage::Handed, Stage::Answered];
    let of_stage = |stage| kept.iter().filter(move |state| state.stage == stage).cloned();
    stages
        .into_iter()
        .filter_map(|stage| of_stage(stage).reduce(|joined, state| joined.common(&state)))
        .collect()
}
