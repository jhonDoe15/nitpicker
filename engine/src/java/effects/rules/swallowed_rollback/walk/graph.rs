//! The methods that run inside a transaction, each worked out once however many transactions reach it: the failures
//! it swallows, and what it runs in the same transaction.
use super::super::after::follow::Swallowed;
use super::super::facts::Kind;
use super::super::failures::exceptions::Exc;
use super::super::failures::raised::{Bound, BoundKey, Raised};
use super::super::tx::managers::Manager;
use super::super::tx::targets::Work;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// How the walk gets into a method: the node whose operands are its parameters and the call to go on after.
#[derive(Clone)]
pub struct Step {
    pub caller: Rc<MethodFlow>,
    pub values: usize,
    pub after: usize,
    pub callee: Rc<MethodFlow>,
}

pub struct Find {
    pub at: usize,
    pub exc: Exc,
    pub swallowed: Swallowed,
}

pub struct Edge {
    pub step: Step,
    pub to: Place,
    bound: Rc<Bound>,
}

/// A method in a transaction of a manager, with what its caller fixes.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Place {
    flow: usize,
    bound: BoundKey,
    manager: Manager,
}

pub struct Inside {
    pub flow: Rc<MethodFlow>,
    pub finds: Vec<Find>,
    pub edges: Vec<Edge>,
}

#[derive(Default)]
pub struct Graph {
    places: HashMap<Place, Rc<Inside>>,
    /// Whether a place, or one it leads to, swallows a failure.
    leads: HashMap<Place, bool>,
}

impl Graph {
    pub fn inside(&self, place: &Place) -> Option<Rc<Inside>> {
        self.places
            .get(place)
            .filter(|_| self.leads.get(place) == Some(&true))
            .cloned()
    }

    /// Works out the method and everything it runs in the transaction.
    pub fn enter(&mut self, raised: &mut Raised<'_>, flow: &Rc<MethodFlow>, manager: &Manager) -> Place {
        let start = Bound::default();
        let first = Place {
            flow: flow.id,
            bound: start.key(),
            manager: manager.clone(),
        };
        let mut queue = vec![(first.clone(), flow.clone(), Rc::new(start))];
        let mut fresh: Vec<Place> = Vec::new();
        while let Some((place, flow, bound)) = queue.pop() {
            if self.places.contains_key(&place) {
                continue;
            }
            let found = Rc::new(inside(raised, &flow, &bound, manager));
            let next = found
                .edges
                .iter()
                .map(|edge| (edge.to.clone(), edge.step.callee.clone(), edge.bound.clone()));
            queue.extend(next);
            fresh.push(place.clone());
            self.places.insert(place, found);
        }
        self.lead(&fresh);
        first
    }

    fn lead(&mut self, fresh: &[Place]) {
        let mut into: HashMap<&Place, Vec<&Place>> = HashMap::new();
        let mut stack: Vec<&Place> = Vec::new();
        for place in fresh {
            let found = &self.places[place];
            if !found.finds.is_empty() || found.edges.iter().any(|edge| self.leads.get(&edge.to) == Some(&true)) {
                stack.push(place);
            }
            found
                .edges
                .iter()
                .for_each(|edge| into.entry(&edge.to).or_default().push(place));
        }
        let mut leading: HashSet<&Place> = HashSet::new();
        while let Some(place) = stack.pop() {
            if leading.insert(place) {
                stack.extend(into.get(place).into_iter().flatten());
            }
        }
        let found: Vec<(Place, bool)> = fresh.iter().map(|one| (one.clone(), leading.contains(one))).collect();
        self.leads.extend(found);
    }
}

fn inside(raised: &mut Raised<'_>, flow: &Rc<MethodFlow>, bound: &Bound, manager: &Manager) -> Inside {
    let (mut finds, mut edges) = (Vec::new(), Vec::new());
    if flow.analyzed() {
        let live = raised.facts.live(flow, &bound.fixed);
        for at in (0..flow.len()).filter(|at| live[*at] && flow.call(*at).is_some()) {
            if raised.follower.can_go_on(flow, at) {
                finds.extend(swallowed(raised, flow, at, bound, manager));
            }
            edges.extend(runs(raised, flow, at, bound, manager));
        }
    }
    Inside {
        flow: flow.clone(),
        finds,
        edges,
    }
}

/// The first handler that goes on after a failure of the call that has marked the transaction.
fn swallowed(
    raised: &mut Raised<'_>,
    flow: &Rc<MethodFlow>,
    at: usize,
    bound: &Bound,
    manager: &Manager,
) -> Option<Find> {
    let mut best: Option<Find> = None;
    for exc in raised
        .call(flow, at, bound, manager)
        .into_iter()
        .filter(|exc| exc.marked.is_some())
    {
        let followed = raised.follower.follow(flow, at, &exc);
        if let Some(first) = followed.goes_on.first()
            && best
                .as_ref()
                .is_none_or(|known| first.position < known.swallowed.position)
        {
            best = Some(Find {
                at,
                exc,
                swallowed: first.clone(),
            });
        }
    }
    best
}

/// What the call runs inside the same transaction.
fn runs(raised: &Raised<'_>, flow: &Rc<MethodFlow>, at: usize, outer: &Bound, manager: &Manager) -> Vec<Edge> {
    let facts = &raised.facts;
    let mut found = Vec::new();
    let mut go = |values: usize, callee: &Rc<MethodFlow>, bound: Bound| {
        let to = Place {
            flow: callee.id,
            bound: bound.key(),
            manager: manager.clone(),
        };
        let step = Step {
            caller: flow.clone(),
            values,
            after: at,
            callee: callee.clone(),
        };
        found.push(Edge {
            step,
            to,
            bound: Rc::new(bound),
        });
    };
    let here = |work: &Work| work.proxied.is_none() && !facts.apart(&work.body);
    let Some(site) = facts.site(flow, at) else { return found };
    match &site.kind {
        Kind::Template(_) | Kind::Unclear => {}
        Kind::Library(works) => {
            let here = works.iter().map(|(_, work)| work).filter(|work| here(work));
            here.for_each(|work| go(work.made, &work.body, Bound::default()));
        }
        Kind::Body {
            body, proxy, handed, ..
        } => {
            let attribute = proxy.attribute();
            if attribute.is_some_and(|one| !one.propagation.joins() || !facts.manager(proxy).same(manager)) {
                return found;
            }
            let bound = raised.inside(flow, at, body, handed, outer);
            for (_, work) in bound
                .works
                .iter()
                .filter(|(slot, work)| here(work) && uses(body, *slot))
            {
                go(work.made, &work.body, Bound::default());
            }
            if attribute.is_none_or(|one| !one.propagation.opens()) {
                go(at, body, bound);
            }
        }
    }
    found
}

/// Whether the method calls the function object in the slot.
fn uses(taker: &MethodFlow, slot: u32) -> bool {
    let origins = Origins::new(taker);
    let calls =
        |node: usize| taker.call(node).is_some() && origins.identity(taker.receiver(node)).parameters.contains(slot);
    taker.analyzed() && (0..taker.len()).any(calls)
}
