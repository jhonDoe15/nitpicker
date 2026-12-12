//! `kinds/Summaries.java`: which kinds of I/O each project method reaches, with the call path to the first one
//! found. The answer depends on the order of the work, so the order is the Java pass's: methods by class name and
//! class-file position, call sites in walk order, rounds until nothing changes (at most 40), the first path per
//! kind wins, paths longer than 6 are dropped, and what a call resolves to is remembered for the round.
//!
//! A dependency class that a module of the same run compiled is not gone over: the summaries of its methods are
//! the ones that module worked out (`imports`), which are final before this view starts. The rounds find short
//! paths before long ones, because a path grows by about one call a round; a final summary would hand its
//! longest path to the first round and so to the first call site that has any. So round `n` reads of such a
//! summary only the paths of up to `n` calls, as if it were still growing.
use super::imports::{Table, Which};
use super::sites::sites;
use super::targets::{Body, Target, Targets};
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

const ROUNDS: usize = 40;
const LONGEST: usize = 6;

/// `kinds/Call.java`: a call site, or the node that makes a method reference, and the method it names.
pub struct Call {
    pub flow: Rc<MethodFlow>,
    pub index: usize,
    pub target: Arc<Member>,
}

/// A `LinkedHashMap` from kind to call path.
#[derive(Debug, Default, Clone)]
pub struct Sum(pub Vec<(String, Rc<Vec<String>>)>);

impl Sum {
    pub fn get(&self, kind: &str) -> Option<&Rc<Vec<String>>> {
        self.0.iter().find(|(known, _)| known == kind).map(|(_, path)| path)
    }

    pub fn contains(&self, kind: &str) -> bool {
        self.get(kind).is_some()
    }
}

/// `Summaries.Classifier`: what a call does by itself, or `None` to ask the summaries of its target. It gets the
/// summaries it classifies for, as a classifier may ask them about other methods;
/// most ignore them.
pub type Classifier = Box<dyn Fn(&Program, &Summaries, &Call) -> Option<Sum>>;

/// What a call resolved to this round: the summary of a method with a body is seen live, as it grows.
#[derive(Clone)]
enum Known {
    Live(Rc<RefCell<Sum>>),
    Fixed(Rc<Sum>),
}

impl Known {
    fn sum(&self) -> Sum {
        match self {
            Known::Live(sum) => sum.borrow().clone(),
            Known::Fixed(sum) => (**sum).clone(),
        }
    }

    fn len(&self) -> usize {
        match self {
            Known::Live(sum) => sum.borrow().0.len(),
            Known::Fixed(sum) => sum.0.len(),
        }
    }
}

/// A summary a call site read while it was classified, and how long it was then.
struct Seen {
    key: String,
    target: (String, String, String),
    len: usize,
}

pub struct Summaries {
    which: Which,
    classifier: Classifier,
    sums: RefCell<HashMap<String, Rc<RefCell<Sum>>>>,
    memo: RefCell<HashMap<String, Known>>,
    trace: RefCell<Option<Vec<Seen>>>,
    targets: Targets,
    imports: RefCell<HashMap<String, Rc<Sum>>>,
    /// While the rounds run: the longest path of another module's summary that this round reads, and whether a
    /// longer one was left out.
    depth: Cell<Option<usize>>,
    held: Cell<bool>,
}

/// `Summaries.label`: `Type.method()` as paths show a call.
pub fn label(owner: &str, name: &str, desc: &str) -> String {
    let receiver = super::first_object_argument(desc).filter(|_| owner.ends_with("ExtensionsKt"));
    let kind = receiver.unwrap_or(owner);
    let simple = kind[kind.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', ".");
    format!("{simple}.{}()", name.strip_suffix("$default").unwrap_or(name))
}

fn by_kind(program: &Program, _summaries: &Summaries, call: &Call) -> Option<Sum> {
    let target = &call.target;
    let kind = program.kinds.direct(&target.owner, &target.name, &target.desc)?;
    Some(Sum(vec![(kind.to_string(), Rc::new(vec![label(&target.owner, &target.name, &target.desc)]))]))
}

impl Summaries {
    pub fn new() -> Summaries {
        Summaries::with(Which::Kinds, Box::new(by_kind))
    }

    pub fn with(which: Which, classifier: Classifier) -> Summaries {
        Summaries {
            which,
            classifier,
            sums: RefCell::default(),
            memo: RefCell::default(),
            trace: RefCell::default(),
            targets: Targets::default(),
            imports: RefCell::default(),
            depth: Cell::new(None),
            held: Cell::new(false),
        }
    }

    /// The rounds skip a site when every summary it read is as long as when it was last classified: summaries only
    /// grow, so it would give the same kinds and paths again, which its method already has or which are too long.
    /// The skip still looks each summary up, so what the memo keeps for the round is the same as without it; a method
    /// no project class declares always reads as empty, so it is not looked up again.
    pub fn compute(&self, program: &Program) {
        let sites = program.summary_sites.get_or_init(|| Rc::new(sites(program))).clone();
        let mut seen: Vec<Vec<Vec<Seen>>> =
            sites.iter().map(|(_, calls)| calls.iter().map(|_| Vec::new()).collect()).collect();
        let mut changed = true;
        for round in 0..ROUNDS {
            if !changed && !self.held.get() {
                break;
            }
            changed = false;
            self.held.set(false);
            self.depth.set(Some(round + 1));
            self.memo.borrow_mut().clear();
            for ((key, calls), seen) in sites.iter().zip(&mut seen) {
                for (call, seen) in calls.iter().zip(seen) {
                    if round > 0 && self.unchanged(program, seen) {
                        continue;
                    }
                    *self.trace.borrow_mut() = Some(Vec::new());
                    let found = self.at(program, call);
                    *seen = self.trace.borrow_mut().take().unwrap_or_default();
                    for (kind, path) in found.0 {
                        changed |= self.put(key, kind, path);
                    }
                }
            }
        }
        self.depth.set(None);
        self.memo.borrow_mut().clear();
    }

    /// Whether every summary a site read is as long as it was; looks them up in the order the site did.
    fn unchanged(&self, program: &Program, seen: &[Seen]) -> bool {
        seen.iter().all(|Seen { key, target: (owner, name, desc), len }| {
            self.known(program, key, owner, name, desc).len() == *len
        })
    }

    fn known(&self, program: &Program, key: &str, owner: &str, name: &str, desc: &str) -> Known {
        if let Some(known) = self.memo.borrow().get(key) {
            return known.clone();
        }
        let known = self.resolve(program, key, owner, name, desc);
        self.memo.borrow_mut().insert(key.to_string(), known.clone());
        known
    }

    /// `Summaries.at`: the kinds a call reaches and the path to each, the call first.
    pub fn at(&self, program: &Program, call: &Call) -> Sum {
        if let Some(direct) = (self.classifier)(program, self, call) {
            return direct;
        }
        let target = &call.target;
        let first = label(&target.owner, &target.name, &target.desc);
        let longer = |(kind, path): (String, Rc<Vec<String>>)| {
            (kind, Rc::new(std::iter::once(first.clone()).chain(path.iter().cloned()).collect()))
        };
        Sum(self.of(program, &target.owner, &target.name, &target.desc).0.into_iter().map(longer).collect())
    }

    fn put(&self, key: &str, kind: String, path: Rc<Vec<String>>) -> bool {
        let sum = self.sums.borrow_mut().entry(key.to_string()).or_default().clone();
        if sum.borrow().contains(&kind) || path.len() > LONGEST {
            return false;
        }
        sum.borrow_mut().0.push((kind, path));
        true
    }

    /// `Summaries.of`: the summary of the method a call resolves to.
    pub fn of(&self, program: &Program, owner: &str, name: &str, desc: &str) -> Sum {
        let key = program::key(owner, name, desc);
        let sum = self.known(program, &key, owner, name, desc).sum();
        let missing = || matches!(*self.targets.get(program, &key, owner, name, desc), Target::Missing);
        if let Some(trace) = self.trace.borrow_mut().as_mut().filter(|_| !missing()) {
            let target = (owner.to_string(), name.to_string(), desc.to_string());
            trace.push(Seen { key, target, len: sum.0.len() });
        }
        sum
    }

    fn resolve(&self, program: &Program, key: &str, owner: &str, name: &str, desc: &str) -> Known {
        let sum_of = |body: &Body| match &body.home {
            Some(_) => Known::Fixed(self.shown(self.import(body))),
            None => self.sums.borrow().get(&body.key).cloned().map_or_else(|| Known::Fixed(Rc::default()), Known::Live),
        };
        match &*self.targets.get(program, key, owner, name, desc) {
            Target::Missing => Known::Fixed(Rc::default()),
            Target::Body(body) => sum_of(body),
            Target::Implementations(bodies) => {
                let mut common: Option<Sum> = None;
                for body in bodies {
                    let sum = body.as_ref().map(|body| sum_of(body).sum()).unwrap_or_default();
                    common = Some(match common {
                        None => sum,
                        Some(mut kept) => {
                            kept.0.retain(|(kind, _)| sum.contains(kind));
                            kept
                        }
                    });
                }
                Known::Fixed(Rc::new(common.unwrap_or_default()))
            }
        }
    }

    /// The summary the module that compiled the body's class worked out.
    fn import(&self, body: &Body) -> Rc<Sum> {
        if let Some(known) = self.imports.borrow().get(&body.key) {
            return known.clone();
        }
        let sum = Rc::new(body.home.as_ref().map(|home| home.sum(self.which, &body.key)).unwrap_or_default());
        self.imports.borrow_mut().insert(body.key.clone(), sum.clone());
        sum
    }

    /// What the current round reads of another module's summary: all of it once the rounds are over.
    fn shown(&self, sum: Rc<Sum>) -> Rc<Sum> {
        let Some(depth) = self.depth.get().filter(|depth| sum.0.iter().any(|(_, path)| path.len() > *depth)) else {
            return sum;
        };
        self.held.set(true);
        Rc::new(Sum(sum.0.iter().filter(|(_, path)| path.len() <= depth).cloned().collect()))
    }

    /// The summaries of the methods of the module's own classes, for the modules that depend on it.
    pub fn export(&self, program: &Program) -> Table {
        let own = |key: &String| program.flow_by_key(key).is_some_and(|flow| !flow.external);
        let plain = |sum: &Rc<RefCell<Sum>>| -> Vec<(String, Vec<String>)> {
            sum.borrow().0.iter().map(|(kind, path)| (kind.clone(), (**path).clone())).collect()
        };
        self.sums.borrow().iter().filter(|(key, _)| own(key)).map(|(key, sum)| (key.clone(), plain(sum))).collect()
    }

    /// The first kind a call reaches: its own, or the first of its target's summary.
    pub fn kind(&self, program: &Program, owner: &str, name: &str, desc: &str) -> Option<String> {
        if let Some(direct) = program.kinds.direct(owner, name, desc) {
            return Some(direct.to_string());
        }
        self.of(program, owner, name, desc).0.first().map(|(kind, _)| kind.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::label;

    #[test]
    fn labels() {
        assert_eq!(label("p/Outer$Inner", "save$default", "(I)V"), "Outer.Inner.save()");
        assert_eq!(label("p/RepoExtensionsKt", "awaitOne", "(Lq/Repo;I)V"), "Repo.awaitOne()");
        assert_eq!(label("p/RepoExtensionsKt", "awaitOne", "([Lq/Repo;)V"), "RepoExtensionsKt.awaitOne()");
    }
}
