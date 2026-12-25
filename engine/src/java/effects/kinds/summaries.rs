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
//!
//! In the pruning view (`Summaries::pruning`, for the loop rule only) a call that passes a literal its target tests
//! sees the target without the branch the test skips (`pruned`), and the sites the loop rule spares (`sites`) are left
//! out. Every other rule reads the plain view.
mod pruned;
mod replaced;
mod resolve;
#[cfg(test)]
mod trace_tests;

use super::imports::{Table, Which};
use super::literals::{Fixed, Literal};
use super::sites::sites;
use super::targets::{Target, Targets};
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use replaced::Replaced;
use resolve::Known;
use rustc_hash::FxHashMap;
use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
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

/// A summary a call site read while it was classified, and how long it was then.
#[derive(Clone)]
struct Seen {
    key: String,
    target: (String, String, String),
    len: usize,
}

/// What a call site read: a summary it read itself, or all an entry of the pruning memo read, kept by reference.
enum Read {
    One(Seen),
    Entry(Rc<[Seen]>),
}

/// The summaries a call site read while it was classified, in the order it read them: each it read itself once, at
/// the shortest length it was read at, and each entry of the pruning memo it took in once, shared with every other
/// site that took it in. A summary only grows, so the site would give the same answer again exactly when each of
/// them is still that long; keeping every read instead repeats a callee's reads once per call to it, which grows
/// with the product of the calls on a path, and copying an entry's reads into each site grows with sites times
/// entry (`pruned`).
#[derive(Default)]
struct Trace {
    reads: Vec<Read>,
    at: FxHashMap<String, usize>,
}

impl Trace {
    fn record(&mut self, seen: Cow<'_, Seen>) {
        match self.at.get(&seen.key).map(|at| &mut self.reads[*at]) {
            Some(Read::One(known)) => known.len = known.len.min(seen.len),
            _ => {
                self.at.insert(seen.key.clone(), self.reads.len());
                self.reads.push(Read::One(seen.into_owned()));
            }
        }
    }

    /// Takes in what an entry of the pruning memo read, once.
    fn take_in(&mut self, entry: &Rc<[Seen]>) {
        let known = |read: &Read| matches!(read, Read::Entry(known) if Rc::ptr_eq(known, entry));
        if !self.reads.iter().any(known) {
            self.reads.push(Read::Entry(entry.clone()));
        }
    }

    /// Every summary read, once each, for an entry of the pruning memo: entries a caller takes in stay flat.
    fn flat(self) -> Rc<[Seen]> {
        let mut flat = Self::default();
        for read in &self.reads {
            match read {
                Read::One(seen) => flat.record(Cow::Borrowed(seen)),
                Read::Entry(entry) => entry.iter().for_each(|seen| flat.record(Cow::Borrowed(seen))),
            }
        }
        flat.reads
            .into_iter()
            .filter_map(|read| if let Read::One(seen) = read { Some(seen) } else { None })
            .collect()
    }
}

/// Every summary a site's reads hold, in the order it read them.
fn each(reads: &[Read]) -> impl Iterator<Item = &Seen> {
    reads.iter().flat_map(|read| match read {
        Read::One(seen) => std::slice::from_ref(seen),
        Read::Entry(entry) => &entry[..],
    })
}

pub struct Summaries {
    which: Which,
    /// Whether a call that passes literals sees its target without the branches they rule out.
    pruning: bool,
    classifier: Classifier,
    sums: RefCell<FxHashMap<String, Rc<RefCell<Sum>>>>,
    memo: RefCell<FxHashMap<String, Known>>,
    /// What `pruned` worked out this round for a target and the literals passed to it at a depth, with the summaries
    /// it read, so a second call with the same literals reads them too.
    pruned: RefCell<FxHashMap<(String, Fixed, usize), (Option<Sum>, Rc<[Seen]>)>>,
    trace: RefCell<Option<Trace>>,
    targets: Targets,
    imports: RefCell<FxHashMap<String, Rc<Sum>>>,
    replaced: Replaced,
    /// While the rounds run: the longest path of another module's summary that this round reads, and whether a
    /// longer one was left out.
    depth: Cell<Option<usize>>,
    held: Cell<bool>,
    /// The position of each method's sites in `Program::summary_sites`, by key.
    positions: OnceCell<FxHashMap<String, usize>>,
    /// Whether a literal left a site out since the flag was last cleared.
    cut: Cell<bool>,
    /// The most summaries one site read, for the tests.
    #[cfg(test)]
    longest: Cell<usize>,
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
    Some(Sum(vec![(
        kind.to_string(),
        Rc::new(vec![label(&target.owner, &target.name, &target.desc)]),
    )]))
}

impl Summaries {
    pub fn new() -> Summaries {
        Summaries::with(Which::Kinds, Box::new(by_kind))
    }

    /// The same summaries in the pruning view: without catch-only calls, function objects kept for later and the
    /// branches literal arguments rule out.
    pub fn sparing(self) -> Summaries {
        Summaries { pruning: true, ..self }
    }

    /// The kinds of I/O as `classifier` sees them, with the branches literal arguments rule out left out, for the
    /// loop rule.
    pub fn pruning(classifier: Classifier) -> Summaries {
        Summaries {
            pruning: true,
            ..Summaries::with(Which::Kinds, classifier)
        }
    }

    pub fn with(which: Which, classifier: Classifier) -> Summaries {
        Summaries {
            which,
            pruning: false,
            classifier,
            sums: RefCell::default(),
            memo: RefCell::default(),
            pruned: RefCell::default(),
            trace: RefCell::default(),
            targets: Targets::default(),
            imports: RefCell::default(),
            replaced: Replaced::default(),
            depth: Cell::new(None),
            held: Cell::new(false),
            positions: OnceCell::new(),
            cut: Cell::new(false),
            #[cfg(test)]
            longest: Cell::new(0),
        }
    }

    /// The rounds skip a site when every summary it read is as long as when it was last classified: summaries only
    /// grow, so it would give the same kinds and paths again, which its method already has or which are too long.
    /// The skip still looks each summary up, so what the memo keeps for the round is the same as without it; a method
    /// no project class declares always reads as empty, so it is not looked up again.
    pub fn compute(&self, program: &Program) {
        let sites = program.summary_sites.get_or_init(|| Rc::new(sites(program))).clone();
        let mut seen: Vec<Vec<Vec<Read>>> = sites
            .iter()
            .map(|(_, calls, _)| calls.iter().map(|_| Vec::new()).collect())
            .collect();
        let mut changed = true;
        for round in 0..ROUNDS {
            if !changed && !self.held.get() {
                break;
            }
            changed = false;
            self.held.set(false);
            self.depth.set(Some(round + 1));
            self.memo.borrow_mut().clear();
            self.pruned.borrow_mut().clear();
            for ((key, calls, spared), seen) in sites.iter().zip(&mut seen) {
                for ((call, spared), seen) in calls.iter().zip(spared).zip(seen) {
                    if (self.pruning && *spared) || (round > 0 && self.unchanged(program, seen)) {
                        continue;
                    }
                    *self.trace.borrow_mut() = Some(Trace::default());
                    let found = self.at(program, call);
                    *seen = self
                        .trace
                        .borrow_mut()
                        .take()
                        .map(|trace| trace.reads)
                        .unwrap_or_default();
                    #[cfg(test)]
                    self.longest.set(self.longest.get().max(each(seen).count()));
                    for (kind, path) in found.0 {
                        changed |= self.put(key, kind, path);
                    }
                }
            }
        }
        self.depth.set(None);
        self.memo.borrow_mut().clear();
        self.pruned.borrow_mut().clear();
    }

    /// Whether every summary a site read is as long as it was; looks them up in the order the site did.
    fn unchanged(&self, program: &Program, reads: &[Read]) -> bool {
        each(reads).all(
            |Seen {
                 key,
                 target: (owner, name, desc),
                 len,
             }| { self.known(program, key, owner, name, desc).len() == *len },
        )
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
        self.at_in(program, call, &[], 0)
    }

    fn at_in(&self, program: &Program, call: &Call, fixed: &[(u32, Literal)], depth: usize) -> Sum {
        if let Some(direct) = (self.classifier)(program, self, call) {
            return direct;
        }
        let target = &call.target;
        let first = label(&target.owner, &target.name, &target.desc);
        let longer = |(kind, path): (String, Rc<Vec<String>>)| {
            (
                kind,
                Rc::new(std::iter::once(first.clone()).chain(path.iter().cloned()).collect()),
            )
        };
        Sum(self
            .reached_in(program, call, fixed, depth)
            .0
            .into_iter()
            .map(longer)
            .collect())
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
            trace.record(Cow::Owned(Seen {
                key,
                target,
                len: sum.0.len(),
            }));
        }
        sum
    }

    /// The summaries of the methods of the module's own classes, for the modules that depend on it.
    pub fn export(&self, program: &Program) -> Table {
        let own = |key: &String| program.flow_by_key(key).is_some_and(|flow| !flow.external);
        let plain = |sum: &Rc<RefCell<Sum>>| -> Vec<(String, Vec<String>)> {
            sum.borrow()
                .0
                .iter()
                .map(|(kind, path)| (kind.clone(), (**path).clone()))
                .collect()
        };
        self.sums
            .borrow()
            .iter()
            .filter(|(key, _)| own(key))
            .map(|(key, sum)| (key.clone(), plain(sum)))
            .collect()
    }

    /// The first kind a call reaches: its own, or the first of its target's summary.
    pub fn kind(&self, program: &Program, owner: &str, name: &str, desc: &str) -> Option<String> {
        if let Some(direct) = program.kinds.direct(owner, name, desc) {
            return Some(direct.to_string());
        }
        self.of(program, owner, name, desc)
            .0
            .first()
            .map(|(kind, _)| kind.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::label;

    #[test]
    fn labels() {
        assert_eq!(label("p/Outer$Inner", "save$default", "(I)V"), "Outer.Inner.save()");
        assert_eq!(
            label("p/RepoExtensionsKt", "awaitOne", "(Lq/Repo;I)V"),
            "Repo.awaitOne()"
        );
        assert_eq!(
            label("p/RepoExtensionsKt", "awaitOne", "([Lq/Repo;)V"),
            "RepoExtensionsKt.awaitOne()"
        );
    }
}
