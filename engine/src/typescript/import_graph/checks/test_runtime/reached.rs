//! What a test reaches over the edges of the graph.
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

pub struct Edge {
    pub target: String,
    pub runtime: bool,
    pub dynamic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Category {
    Direct,
    Dynamic,
    Transitive,
    Subprocess,
    TypeOnly,
    Nothing,
}

impl Category {
    pub fn name(self) -> &'static str {
        match self {
            Category::Direct => "direct-production-runtime",
            Category::Dynamic => "dynamic-production-runtime",
            Category::Transitive => "transitive-production-runtime",
            Category::Subprocess => "subprocess-production-runtime",
            Category::TypeOnly => "type-only-production-dependency",
            Category::Nothing => "no-production-runtime",
        }
    }

    /// What is wrong with a test of this category, `None` for one that runs production code.
    pub fn message(self) -> Option<&'static str> {
        match self {
            Category::TypeOnly => Some(concat!(
                "Test reaches production code only through type-only imports. ",
                "Import and run the production code it is about, or delete the test"
            )),
            Category::Nothing => Some(concat!(
                "Test runs no production code: nothing it imports or references, directly or through test helpers, ",
                "is production code. Test the production code it is about, or delete the test"
            )),
            _ => None,
        }
    }
}

pub struct Reach<'e> {
    edges: &'e HashMap<&'e str, Vec<Edge>>,
    is_production: &'e dyn Fn(&str) -> bool,
    known: RefCell<HashMap<&'e str, bool>>,
}

impl<'e> Reach<'e> {
    pub fn new(edges: &'e HashMap<&'e str, Vec<Edge>>, is_production: &'e dyn Fn(&str) -> bool) -> Reach<'e> {
        Reach {
            edges,
            is_production,
            known: RefCell::default(),
        }
    }

    fn is_production(&self, file: &'e str) -> bool {
        let known = self.known.borrow().get(file).copied();
        known.unwrap_or_else(|| {
            let found = (self.is_production)(file);
            self.known.borrow_mut().insert(file, found);
            found
        })
    }

    fn from(&self, file: &str) -> &'e [Edge] {
        self.edges.get(file).map_or(&[], Vec::as_slice)
    }

    /// The starts and every file reached from them over the edges that count.
    fn reached(&self, starts: impl IntoIterator<Item = &'e str>, counts: fn(&Edge) -> bool) -> HashSet<&'e str> {
        let mut pending: Vec<&'e str> = starts.into_iter().collect();
        let mut reached = HashSet::new();
        while let Some(file) = pending.pop() {
            if reached.insert(file) {
                let targets = self.from(file).iter().filter(|edge| counts(edge));
                pending.extend(targets.map(|edge| edge.target.as_str()));
            }
        }
        reached
    }

    /// `is_started` says of the files a test runs whether they start the production code in a process of its own.
    pub fn category(&self, test: &'e str, is_started: impl FnOnce(&HashSet<&str>) -> bool) -> Category {
        let direct = || self.from(test).iter().filter(|edge| edge.runtime);
        let mut production = direct().filter(|edge| self.is_production(&edge.target)).peekable();
        if production.peek().is_some() {
            return if production.all(|edge| edge.dynamic) {
                Category::Dynamic
            } else {
                Category::Direct
            };
        }
        let run = self.reached(direct().map(|edge| edge.target.as_str()), |edge| edge.runtime);
        if run.iter().any(|file| self.is_production(file)) {
            return Category::Transitive;
        }
        if is_started(&run) {
            return Category::Subprocess;
        }
        let of_types = run.iter().copied().chain([test]).flat_map(|file| self.from(file));
        let crossed = of_types.filter(|edge| !edge.runtime).map(|edge| edge.target.as_str());
        let typed = self.reached(crossed, |_| true);
        if typed.iter().any(|file| self.is_production(file)) {
            Category::TypeOnly
        } else {
            Category::Nothing
        }
    }
}
