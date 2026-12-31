//! Findings whose value comes from parameters of their method wait for the whole run: each parameter takes the
//! worst value that the calls of the run hand it, also through the parameters of other methods. The bodies that
//! hold no sink are not worked out while the run reads them; the calls they make are noted, and the bodies that
//! call a method with a waiting finding are worked out at the end, and then those that call them in turn.
use super::calls::{Key, Site};
use super::flow::{Flow, Mode, Shared};
use super::injection;
use super::servlet;
use super::{Level, THIS, Value};
use crate::engine::finding::Finding;
use crate::engine::source::Up;
use crate::java::spotbugs::nulls::Elsewhere;
use crate::java::types::project::JavaProject;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use tree_sitter::Node;

/// A finding whose value comes from parameters of its method, waiting for the calls of the run.
pub struct Waiting {
    pub method: Key,
    pub pattern: &'static str,
    pub params: u64,
    pub level: Level,
    pub finding: Finding,
}

/// A body not worked out yet: the class whose file holds it, the class it belongs to, the method it is, and
/// where it and its parameters sit in the file.
pub struct Body {
    pub file: String,
    pub own: String,
    pub method: Option<Key>,
    pub at: (usize, usize, u16),
    pub parameters: Option<(usize, usize, u16)>,
}

/// Findings that parameters reach, and the calls of the run with the method making each and whether its class
/// holds a servlet response (`servlet.rs`). Calls made in anonymous classes are not kept: they do not count.
#[derive(Default)]
pub struct Derived {
    pub waiting: Mutex<Vec<Waiting>>,
    pub sites: Mutex<Vec<(Option<Key>, Site, bool)>>,
    pub bodies: Mutex<Vec<Body>>,
    /// The bodies not worked out yet that call each method of the run.
    pub callers: Mutex<HashMap<Key, Vec<usize>>>,
}

/// What the calls of the run hand a parameter, worst last: no call, or only values that come from parameters
/// nothing is known about (`None`), then safe, unknown and tainted values.
type Handed = Option<Level>;

/// The calls of the run with a number for each method, so that the rounds below compare no names.
struct Calls<'s> {
    methods: HashMap<&'s Key, usize>,
    /// The calling method, the called one, what it is handed and whether the caller's class holds a servlet response.
    made: Vec<(Option<usize>, usize, &'s [Value], bool)>,
}

impl<'s> Calls<'s> {
    fn of(sites: &'s [(Option<Key>, Site, bool)]) -> Self {
        let mut methods = HashMap::new();
        let mut number = |key: &'s Key| {
            let next = methods.len();
            *methods.entry(key).or_insert(next)
        };
        let made = sites
            .iter()
            .map(|(caller, site, answers)| {
                let caller = caller.as_ref().map(&mut number);
                (caller, number(&site.callee), &site.arguments[..], *answers)
            })
            .collect();
        Calls { methods, made }
    }

    /// What each parameter of each method is handed, worked out until nothing changes. A value that `pattern` takes as
    /// cleaned counts as safe, though it still comes from the parameters it comes from. With `answering`, only the
    /// calls made in classes that hold a servlet response count.
    fn parameters(&self, pattern: &str, answering: bool) -> Vec<Vec<Handed>> {
        let mut levels: Vec<Vec<Handed>> = vec![Vec::new(); self.methods.len()];
        loop {
            let mut changed = false;
            for (caller, callee, arguments, _) in self.made.iter().filter(|made| made.3 || !answering) {
                for (position, argument) in arguments.iter().enumerate() {
                    let level = match injection::cleaned(pattern, argument.tags) {
                        true => Level::Safe,
                        false => argument.level,
                    };
                    let params = argument.params & !THIS;
                    let mut handed = (params == 0 || level > Level::Safe).then_some(level);
                    if argument.params & THIS != 0 {
                        handed = handed.max(Some(Level::Unknown));
                    }
                    for bit in (0..63).filter(|bit| params & (1 << bit) != 0) {
                        let from = match caller {
                            Some(caller) => levels[*caller].get(bit).copied().flatten(),
                            None => Some(Level::Unknown),
                        };
                        handed = handed.max(from);
                    }
                    let known = &mut levels[*callee];
                    if known.len() <= position {
                        known.resize(position + 1, None);
                    }
                    if handed > known[position] {
                        known[position] = handed;
                        changed = true;
                    }
                }
            }
            if !changed {
                return levels;
            }
        }
    }
}

fn find(root: Node<'_>, (start, end, kind): (usize, usize, u16)) -> Option<Node<'_>> {
    let mut node = root.descendant_for_byte_range(start, end)?;
    while node.kind_id() != kind || node.start_byte() != start || node.end_byte() != end {
        node = node.up()?;
    }
    Some(node)
}

impl Derived {
    /// Works out bodies of one file noted earlier: the calls each makes and whether its class holds a servlet response.
    fn work(project: &JavaProject, elsewhere: &Elsewhere, bodies: &[&Body]) -> Vec<(Option<Key>, Site, bool)> {
        let Some(first) = bodies.first() else { return Vec::new() };
        let made = elsewhere.within(project, &first.file, |other| {
            let root = other.file.tree.root_node();
            let shared = Shared::new(other);
            let mut gates: HashMap<&str, bool> = HashMap::new();
            let mut made = Vec::new();
            for body in bodies {
                let Some(node) = find(root, body.at) else { continue };
                let parameters = body.parameters.and_then(|at| find(root, at));
                let flow = Flow::new(&shared, &body.own, node, parameters, Mode::Report).run();
                let answers = *gates.entry(&body.own).or_insert_with(|| {
                    let class = other.classes.get(&body.own);
                    class.is_some_and(|class| servlet::answers(other, *class))
                });
                let sites = flow.sites.into_iter();
                made.extend(sites.map(|site| (body.method.clone(), site, answers)));
            }
            made
        });
        made.unwrap_or_default()
    }

    /// Works out the bodies that call the methods with waiting findings, then those that hand these calls their
    /// own parameters, in rounds until no new method needs its callers. The files of a round are read side by side.
    fn reach(&self, project: &JavaProject, elsewhere: &Elsewhere, waiting: &[Waiting]) {
        let (Ok(bodies), Ok(callers), Ok(mut sites)) = (self.bodies.lock(), self.callers.lock(), self.sites.lock())
        else {
            return;
        };
        let mut asked: HashSet<Key> = HashSet::new();
        let mut worked: HashSet<usize> = HashSet::new();
        let mut pending: HashSet<Key> = waiting.iter().map(|waiting| waiting.method.clone()).collect();
        while !pending.is_empty() {
            let mut files: BTreeMap<&str, Vec<&Body>> = BTreeMap::new();
            for body in pending.iter().filter_map(|method| callers.get(method)).flatten() {
                if worked.insert(*body) {
                    let body = &bodies[*body];
                    files.entry(&body.file).or_default().push(body);
                }
            }
            let files: Vec<Vec<&Body>> = files.into_values().collect();
            let made: Vec<_> = files
                .par_iter()
                .flat_map_iter(|bodies| Self::work(project, elsewhere, bodies))
                .collect();
            sites.extend(made);
            let passes = |site: &Site| {
                pending.contains(&site.callee) && site.arguments.iter().any(|argument| argument.params & !THIS != 0)
            };
            let handing = sites.iter().filter(|(_, site, _)| passes(site));
            let next: HashSet<Key> = handing.filter_map(|(caller, _, _)| caller.clone()).collect();
            asked.extend(pending);
            pending = next.into_iter().filter(|method| !asked.contains(method)).collect();
        }
    }

    pub fn settle(&self, project: &JavaProject, elsewhere: &Elsewhere, out: &mut Vec<Finding>) {
        let Ok(mut waiting) = self.waiting.lock() else { return };
        if waiting.is_empty() {
            return;
        }
        self.reach(project, elsewhere, &waiting);
        let Ok(sites) = self.sites.lock() else { return };
        let calls = Calls::of(&sites);
        let groups: BTreeMap<&str, &str> = waiting
            .iter()
            .map(|waiting| (injection::group(waiting.pattern), waiting.pattern))
            .collect();
        let levels: HashMap<&str, Vec<Vec<Handed>>> = groups
            .into_par_iter()
            .map(|(group, pattern)| (group, calls.parameters(pattern, injection::answering(pattern))))
            .collect();
        for Waiting {
            method,
            pattern,
            params,
            level,
            mut finding,
        } in waiting.drain(..)
        {
            let handed = calls
                .methods
                .get(&method)
                .map(|method| &levels[injection::group(pattern)][*method]);
            let levels = (0..63).filter(|bit| params & (1 << bit) != 0).map(|bit| {
                handed
                    .and_then(|handed| handed.get(bit).copied().flatten())
                    .unwrap_or(Level::Unknown)
            });
            if let Some(priority) = injection::priority(pattern, levels.fold(level, Level::max)) {
                finding.priority = Some(priority);
                out.push(finding);
            }
        }
    }
}
