//! The exceptions that can leave a method or a call, and which of them have marked the transaction.
use super::super::after::follow::Follower;
use super::super::constants::{self, Fixed};
use super::super::facts::{Facts, Kind, Site};
use super::super::tx::attributes::{self, Proxy};
use super::super::tx::managers::Manager;
use super::super::tx::targets::{self, Work};
use super::exceptions::{self, Exc, RUNTIME, add};
use super::rows::Given;
use super::sources::Sources;
use crate::java::bytecode::code::opcodes::{ARETURN, ATHROW};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::reach;
use crate::java::effects::kinds::summaries;
use std::collections::HashMap;
use std::rc::Rc;

const DATA: &str = "org/springframework/dao/DataAccessException";
const NONE_FOUND: &str = "java/util/NoSuchElementException";
const DEPTH: usize = 12;

/// What the caller fixes of the parameters of a method: function objects, by slot, and constants.
#[derive(Default)]
pub struct Bound {
    pub works: Vec<(u32, Work)>,
    pub fixed: Fixed,
    pub given: Given,
}

impl Bound {
    /// The part of it that tells two visits of a method apart.
    pub fn key(&self) -> BoundKey {
        (
            self.works.iter().map(|(slot, work)| (*slot, work.body.id)).collect(),
            self.fixed.clone(),
            self.given.clone(),
        )
    }
}

/// The function objects by slot and body, the constants and the rows.
pub type BoundKey = (Vec<(u32, usize)>, Fixed, Given);
type Key = (usize, BoundKey, Manager);

pub struct Raised<'a> {
    pub facts: Rc<Facts<'a>>,
    pub follower: Follower<'a>,
    sources: Sources<'a>,
    known: HashMap<Key, Rc<Vec<Exc>>>,
    depth: usize,
}

impl<'a> Raised<'a> {
    pub fn new(facts: Rc<Facts<'a>>) -> Raised<'a> {
        let (follower, sources) = (Follower::new(facts.clone()), Sources::new(facts.clone()));
        Raised {
            facts,
            follower,
            sources,
            known: HashMap::new(),
            depth: 0,
        }
    }

    /// Whether only the object itself calls the method, so that its annotation does nothing.
    pub fn only_itself(&self, flow: &MethodFlow) -> bool {
        self.sources.rows.callers.only_itself(flow)
    }

    /// What the call at the node fixes in the body it runs.
    pub fn inside(
        &self,
        flow: &Rc<MethodFlow>,
        at: usize,
        body: &MethodFlow,
        handed: &[(usize, Work)],
        outer: &Bound,
    ) -> Bound {
        Bound {
            works: targets::bind(body, handed),
            fixed: constants::passed(flow, at, body, &outer.fixed),
            given: self.sources.rows.given(flow, at, body, &outer.given),
        }
    }

    /// The exceptions that can leave the method, inside a transaction of the manager. What a handler throws counts
    /// with the failure that leads there, and only when that one is known.
    pub fn leaving(&mut self, flow: &Rc<MethodFlow>, bound: &Bound, manager: &Manager) -> Rc<Vec<Exc>> {
        let key = (flow.id, bound.key(), manager.clone());
        if let Some(known) = self.known.get(&key) {
            return known.clone();
        }
        if self.depth >= DEPTH || !flow.analyzed() {
            return Rc::default();
        }
        self.known.insert(key.clone(), Rc::default());
        self.depth += 1;
        let mut found = Vec::new();
        let live = self.facts.live(flow, &bound.fixed);
        let usual = reach::unhandled(flow);
        for at in (0..flow.len()).filter(|at| live[*at]) {
            let raised = match flow.is(at, ATHROW) {
                true if !usual[at] => continue,
                true => exceptions::thrown(self.facts.program, flow, at, None)
                    .into_iter()
                    .collect(),
                false => self.call(flow, at, bound, manager),
            };
            for exc in raised {
                for left in &self.follower.follow(flow, at, &exc).escapes {
                    add(
                        &mut found,
                        Exc {
                            at: exc.at.clone(),
                            marked: exc.marked.clone(),
                            ..left.clone()
                        },
                    );
                }
            }
        }
        self.depth -= 1;
        let found = Rc::new(found);
        self.known.insert(key, found.clone());
        found
    }

    /// The first call of the method that marks the transaction.
    fn first_marking(&mut self, flow: &Rc<MethodFlow>, manager: &Manager) -> Option<usize> {
        let marks = |one: &Exc| one.marked.is_some();
        (0..flow.len()).find(|at| self.call(flow, *at, &Bound::default(), manager).iter().any(marks))
    }

    /// A call of a function object the method was handed.
    fn handed(&mut self, flow: &MethodFlow, at: usize, bound: &Bound, manager: &Manager) -> Option<Vec<Exc>> {
        if bound.works.is_empty() {
            return None;
        }
        let parameters = Origins::new(flow).identity(flow.receiver(at)).parameters;
        let work = bound
            .works
            .iter()
            .find(|(slot, _)| parameters.contains(*slot))?
            .1
            .clone();
        let mut found = self.work(&work, manager);
        let site = self.first_marking(&work.body, manager);
        for exc in found.iter_mut().filter(|exc| exc.marked.is_some()) {
            exc.at = site.map(|at| (work.body.clone(), at));
        }
        Some(found)
    }

    /// What running a function object raises.
    pub fn work(&mut self, work: &Work, manager: &Manager) -> Vec<Exc> {
        if self.facts.apart(&work.body) {
            return Vec::new();
        }
        let inner = self.leaving(&work.body, &Bound::default(), manager).to_vec();
        let Some(target) = &work.proxied else { return inner };
        let proxy = self.facts.proxy(&target.owner, &target.name, &target.desc);
        self.through(
            inner,
            &proxy,
            manager,
            &summaries::label(&target.owner, &target.name, &target.desc),
        )
    }

    /// The exceptions of a method as they arrive at its caller, through the proxy when there is one.
    fn through(&self, inner: Vec<Exc>, proxy: &Proxy, manager: &Manager, label: &str) -> Vec<Exc> {
        let attribute = proxy.attribute();
        let joins = attribute.is_some_and(|one| one.propagation.joins() && self.facts.manager(proxy).same(manager));
        let index = &self.facts.program.index;
        let pass = |mut exc: Exc| {
            exc.at = None;
            exc.direct &= matches!(proxy, Proxy::Nothing);
            let path = exc.marked.take();
            let rolls = attribute.is_some_and(|one| one.rolls_back(index, &exc.kind, exc.open()));
            exc.marked = match (proxy, path) {
                (Proxy::Unclear, _) => None,
                (Proxy::Transaction(_), _) if !joins => None,
                (Proxy::Transaction(_), _) if rolls => Some(Rc::new(vec![label.to_string()])),
                (_, path) => {
                    path.map(|path| Rc::new(std::iter::once(label.to_string()).chain(path.iter().cloned()).collect()))
                }
            };
            exc
        };
        inner.into_iter().map(pass).collect()
    }

    fn template(&mut self, flow: &Rc<MethodFlow>, at: usize, site: &Site, manager: &Manager) -> Vec<Exc> {
        let Kind::Template(template) = &site.kind else {
            return Vec::new();
        };
        let joins = template
            .as_ref()
            .as_ref()
            .is_some_and(|one| one.propagation.joins() && one.manager.same(manager));
        let label = summaries::label(&site.call.owner, &site.call.name, &site.call.desc);
        let mut inner = Vec::new();
        for (_, work) in targets::handed_over(self.facts.program, flow, at) {
            self.work(&work, manager)
                .into_iter()
                .for_each(|exc| add(&mut inner, exc));
        }
        for exc in &mut inner {
            let marks = exc.marked.is_some() || attributes::unchecked(&self.facts.program.index, &exc.kind);
            exc.marked = (joins && marks).then(|| Rc::new(vec![label.clone()]));
            exc.direct = false;
        }
        inner
    }

    /// `orElseThrow`: what its supplier makes, or the exception of an empty `Optional`.
    fn or_else_throw(&mut self, flow: &Rc<MethodFlow>, at: usize) -> Vec<Exc> {
        let uses = self.facts.program.lambdas(flow);
        let references = uses
            .iter()
            .filter(|made| made.consumer == Some(at))
            .filter_map(|made| made.reference.as_ref());
        if let Some(constructor) = references.into_iter().find(|target| &*target.name == "<init>") {
            return vec![Exc::exactly(&constructor.owner)];
        }
        let handed = targets::handed_over(self.facts.program, flow, at);
        if handed.is_empty() {
            let supplied = flow.argument(at, 0).is_some();
            return if supplied {
                Vec::new()
            } else {
                vec![Exc::exactly(NONE_FOUND)]
            };
        }
        let mut found = Vec::new();
        for (_, work) in handed {
            let body = &work.body;
            let made = (0..body.len()).filter(|at| body.is(*at, ARETURN));
            made.filter_map(|at| exceptions::thrown(self.facts.program, body, at, None))
                .for_each(|exc| add(&mut found, exc));
        }
        found
    }

    /// What the call raises.
    pub fn call(&mut self, flow: &Rc<MethodFlow>, at: usize, bound: &Bound, manager: &Manager) -> Vec<Exc> {
        if let Some(found) = self.handed(flow, at, bound, manager) {
            return found;
        }
        let Some(site) = self.facts.site(flow, at) else {
            return Vec::new();
        };
        if matches!(site.kind, Kind::Template(_)) {
            return self.template(flow, at, &site, manager);
        }
        if &*site.call.owner == "java/util/Optional" && &*site.call.name == "orElseThrow" {
            return self.or_else_throw(flow, at);
        }
        if let Some((found, own)) = &*self.sources.direct(flow, at, &bound.given) {
            let mut found = found.clone();
            found
                .iter_mut()
                .filter(|_| !own.same(manager))
                .for_each(|exc| exc.marked = None);
            return found;
        }
        let mut found = Vec::new();
        for declared in targets::declared(self.facts.program, &site.call) {
            if let Some(exc) = exceptions::declared_by(&declared, &site.call.owner) {
                add(&mut found, exc);
            }
        }
        match &site.kind {
            Kind::Unclear | Kind::Template(_) => found,
            Kind::Library(works) => {
                for (_, work) in works {
                    self.work(work, manager)
                        .into_iter()
                        .for_each(|exc| add(&mut found, exc));
                }
                found
            }
            Kind::Body {
                body,
                proxied,
                proxy,
                handed,
            } => {
                let bound = self.inside(flow, at, body, handed, bound);
                let inside = if proxy.attribute().is_some() {
                    self.facts.manager(proxy)
                } else {
                    manager.clone()
                };
                let mut inner = self.leaving(body, &bound, &inside).to_vec();
                for exc in found {
                    add(&mut inner, exc);
                }
                if *proxied && targets::annotated(body, targets::REPOSITORY) {
                    inner.iter_mut().for_each(translate);
                }
                let label = summaries::label(&site.call.owner, &site.call.name, &site.call.desc);
                self.through(inner, proxy, manager, &label)
            }
        }
    }
}

/// What the proxy of a `@Repository` makes of an exception of JPA.
fn translate(exc: &mut Exc) {
    if exc.kind.ends_with("/persistence/PersistenceException") {
        let (marked, at, direct) = (exc.marked.take(), exc.at.take(), exc.direct);
        *exc = Exc {
            direct,
            marked,
            at,
            ..Exc::from_library(DATA, DATA)
        };
    } else if &*exc.kind == RUNTIME {
        exc.known = exceptions::Known::AtLeast;
    }
}
