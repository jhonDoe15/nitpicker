//! The exceptions that can leave a method or a call, and which of them have marked the transaction.
use super::super::constants::{self, Fixed};
use super::super::handlers::{self, Exc, RUNTIME, add};
use super::super::tx::attributes::{self, Attribute};
use super::super::tx::targets::{self, Work};
use super::super::tx::transactions;
use super::sources;
use crate::java::bytecode::code::opcodes::{ATHROW, INVOKESPECIAL};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries::{self, Call};
use crate::java::effects::starts;
use std::collections::HashMap;
use std::rc::Rc;

const REPOSITORY: &str = "Lorg/springframework/stereotype/Repository;";
const NONE_FOUND: &str = "java/util/NoSuchElementException";
const DEPTH: usize = 12;

/// What the caller fixes of the parameters of a method: function objects, by slot, and constants.
#[derive(Default)]
pub struct Bound {
    pub works: Vec<(u32, Work)>,
    pub fixed: Fixed,
}

type Key = (usize, Vec<(u32, usize)>, Fixed, String);

pub struct Raised<'a> {
    pub program: &'a Program,
    known: HashMap<Key, Rc<Vec<Exc>>>,
    managers: HashMap<String, String>,
    depth: usize,
}

impl<'a> Raised<'a> {
    pub fn new(program: &'a Program) -> Raised<'a> {
        Raised { program, known: HashMap::new(), managers: HashMap::new(), depth: 0 }
    }

    pub fn manager(&mut self, name: &str) -> String {
        let program = self.program;
        let found = self.managers.entry(name.to_string()).or_insert_with(|| transactions::manager(program, name));
        found.clone()
    }

    /// The exceptions that can leave the method, inside a transaction of the manager.
    pub fn leaving(&mut self, flow: &Rc<MethodFlow>, bound: &Bound, manager: &str) -> Rc<Vec<Exc>> {
        let slots = bound.works.iter().map(|(slot, work)| (*slot, work.body.id)).collect();
        let key = (flow.id, slots, bound.fixed.clone(), manager.to_string());
        if let Some(known) = self.known.get(&key) {
            return known.clone();
        }
        if self.depth >= DEPTH || !flow.analyzed() {
            return Rc::default();
        }
        self.known.insert(key.clone(), Rc::default());
        self.depth += 1;
        let mut found = Vec::new();
        let live = constants::live(flow, &bound.fixed);
        for at in (0..flow.len()).filter(|at| live[*at]) {
            let raised = match flow.is(at, ATHROW) {
                true => handlers::thrown(flow, at, None).into_iter().collect(),
                false => self.call(flow, at, bound, manager),
            };
            for exc in raised {
                for left in handlers::follow(self.program, flow, at, &exc).escapes {
                    add(&mut found, left);
                }
            }
        }
        self.depth -= 1;
        let found = Rc::new(found);
        self.known.insert(key, found.clone());
        found
    }

    /// The first call of the method that marks the transaction.
    fn first_marking(&mut self, flow: &Rc<MethodFlow>, manager: &str) -> Option<usize> {
        let marks = |one: &Exc| one.marked.is_some();
        (0..flow.len()).find(|at| self.call(flow, *at, &Bound::default(), manager).iter().any(marks))
    }

    /// A call of a function object the method was handed.
    fn handed(&mut self, flow: &MethodFlow, at: usize, bound: &Bound, manager: &str) -> Option<Vec<Exc>> {
        if bound.works.is_empty() {
            return None;
        }
        let parameters = Origins::new(flow).identity(flow.receiver(at)).parameters;
        let work = bound.works.iter().find(|(slot, _)| parameters.contains(*slot))?.1.clone();
        let mut found = self.work(&work, manager);
        let site = self.first_marking(&work.body, manager);
        for exc in found.iter_mut().filter(|exc| exc.marked.is_some()) {
            exc.at = site.map(|at| (work.body.clone(), at));
        }
        Some(found)
    }

    /// What running a function object raises.
    pub fn work(&mut self, work: &Work, manager: &str) -> Vec<Exc> {
        let inner = self.leaving(&work.body, &Bound::default(), manager).to_vec();
        let Some(target) = &work.proxied else { return inner };
        let attribute = attributes::attribute(self.program, &target.owner, &target.name, &target.desc);
        let label = summaries::label(&target.owner, &target.name, &target.desc);
        self.through(inner, attribute.as_ref(), manager, &label)
    }

    /// The exceptions of a method as they arrive at its caller, through the proxy when there is one.
    fn through(&mut self, inner: Vec<Exc>, proxy: Option<&Attribute>, manager: &str, label: &str) -> Vec<Exc> {
        let joins = proxy.map(|one| one.propagation.joins() && self.manager(&one.manager) == manager);
        let index = &self.program.index;
        let pass = |mut exc: Exc| {
            exc.at = None;
            let path = exc.marked.take();
            let rolls = proxy.is_some_and(|one| one.rolls_back(index, &exc.kind, exc.open));
            exc.marked = match (joins, path) {
                (Some(false), _) => None,
                (Some(true), _) if rolls => Some(Rc::new(vec![label.to_string()])),
                (_, Some(path)) => {
                    Some(Rc::new(std::iter::once(label.to_string()).chain(path.iter().cloned()).collect()))
                }
                (_, None) => None,
            };
            exc
        };
        inner.into_iter().map(pass).collect()
    }

    fn template(&mut self, flow: &Rc<MethodFlow>, at: usize, manager: &str) -> Vec<Exc> {
        let mut inner = Vec::new();
        for (_, work) in targets::handed_over(self.program, flow, at) {
            self.work(&work, manager).into_iter().for_each(|exc| add(&mut inner, exc));
        }
        let joins = transactions::template(self.program, flow, at).is_some_and(|one| one.joins());
        let Some(call) = flow.call(at) else { return Vec::new() };
        let label = summaries::label(&call.owner, &call.name, &call.desc);
        for exc in &mut inner {
            if !joins {
                exc.marked = None;
            } else if exc.marked.is_some() || attributes::unchecked(&self.program.index, &exc.kind) {
                exc.marked = Some(Rc::new(vec![label.clone()]));
            }
        }
        inner
    }

    /// `orElseThrow`: what its supplier makes, or the exception of an empty `Optional`.
    fn or_else_throw(&mut self, flow: &Rc<MethodFlow>, at: usize) -> Vec<Exc> {
        let handed = targets::handed_over(self.program, flow, at);
        if handed.is_empty() {
            let supplied = flow.argument(at, 0).is_some();
            return if supplied { Vec::new() } else { vec![Exc::new(NONE_FOUND, false)] };
        }
        let mut found = Vec::new();
        for (_, work) in handed {
            let body = &work.body;
            let made = (0..body.len()).filter(|at| body.opcode(*at) == 0xb0);
            made.filter_map(|at| handlers::thrown(body, at, None)).for_each(|exc| add(&mut found, exc));
        }
        found
    }

    /// Whether the call runs through the proxy of another object.
    pub fn proxied(&self, flow: &Rc<MethodFlow>, at: usize) -> bool {
        let Some(target) = flow.call(at).filter(|_| !flow.is(at, INVOKESPECIAL)) else { return false };
        starts::proxied(self.program, &Call { flow: flow.clone(), index: at, target: target.clone() })
    }

    /// What the call raises.
    pub fn call(&mut self, flow: &Rc<MethodFlow>, at: usize, bound: &Bound, manager: &str) -> Vec<Exc> {
        let Some(call) = flow.call(at).cloned() else { return Vec::new() };
        if let Some(found) = self.handed(flow, at, bound, manager) {
            return found;
        }
        if targets::is_template(self.program, &call) {
            return self.template(flow, at, manager);
        }
        if &*call.owner == "java/util/Optional" && &*call.name == "orElseThrow" {
            return self.or_else_throw(flow, at);
        }
        if let Some(found) = sources::direct(self.program, flow, at) {
            return found;
        }
        let mut found = Vec::new();
        for declared in targets::declared(self.program, &call) {
            add(&mut found, Exc::new(&declared, true));
        }
        let candidates = targets::candidates(self.program, flow, at, &call);
        if candidates.is_empty() {
            for (_, work) in targets::run_here(self.program, flow, at) {
                self.work(&work, manager).into_iter().for_each(|exc| add(&mut found, exc));
            }
            return found;
        }
        let proxied = self.proxied(flow, at);
        let label = summaries::label(&call.owner, &call.name, &call.desc);
        let handed = targets::handed_over(self.program, flow, at);
        let (mut marks, mut all) = (true, Vec::new());
        for body in candidates {
            if targets::asynchronous(self.program, &body) {
                marks = false;
                continue;
            }
            let works = targets::bind(&body, &handed);
            let bound = Bound { works, fixed: constants::passed(flow, at, &body, &bound.fixed) };
            let attribute = proxied
                .then(|| attributes::attribute(self.program, body.owner_name(), &call.name, &call.desc))
                .flatten();
            let manager_inside = attribute.as_ref().map(|one| self.manager(&one.manager));
            let mut inner = self.leaving(&body, &bound, manager_inside.as_deref().unwrap_or(manager)).to_vec();
            for exc in &found {
                add(&mut inner, exc.clone());
            }
            if proxied && targets::annotated(&body, REPOSITORY) {
                inner.iter_mut().for_each(translate);
            }
            let out = self.through(inner, attribute.as_ref(), manager, &label);
            marks &= out.iter().any(|exc| exc.marked.is_some());
            all.extend(out);
        }
        let mut result = Vec::new();
        for mut exc in all {
            if !marks {
                exc.marked = None;
            }
            add(&mut result, exc);
        }
        result
    }
}

/// What the proxy of a `@Repository` makes of an exception of JPA.
fn translate(exc: &mut Exc) {
    if exc.kind.ends_with("/persistence/PersistenceException") {
        exc.kind = "org/springframework/dao/DataAccessException".into();
    } else if &*exc.kind == RUNTIME {
        exc.open = true;
    }
}
