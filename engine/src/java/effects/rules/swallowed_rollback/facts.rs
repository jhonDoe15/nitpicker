//! What the parts of the rule ask about the same call sites and methods again and again, worked out once.
use super::constants::Fixed;
use super::failures::callers::Callers;
use super::tx::attributes::{self, Proxy};
use super::tx::library::Library;
use super::tx::managers::{Manager, Managers};
use super::tx::targets::{self, Bodies, Target, Work};
use super::tx::templates::{Template, Templates};
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries::Call;
use crate::java::effects::starts;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// A call site: what it runs, and what a proxy around the receiver adds.
pub struct Site {
    pub call: Arc<Member>,
    pub kind: Kind,
}

pub enum Kind {
    /// A `TransactionTemplate` runs a callback.
    Template(Option<Template>),
    /// A body of the project. `proxied` when a proxy is on the way that does something.
    Body {
        body: Rc<MethodFlow>,
        proxied: bool,
        proxy: Proxy,
        handed: Vec<(usize, Work)>,
    },
    /// Library code, with the function objects it runs before it returns.
    Library(Vec<(usize, Work)>),
    /// The code does not show what runs, or on which thread or in which transaction.
    Unclear,
}

type Method = (String, Arc<str>, Arc<str>);
/// What is known by a key, filled as the rule asks.
type Memo<K, V> = RefCell<HashMap<K, V>>;

pub struct Facts<'a> {
    pub program: &'a Program,
    pub managers: Rc<Managers>,
    templates: Templates<'a>,
    library: Library,
    sites: Memo<(usize, usize), Option<Rc<Site>>>,
    proxies: Memo<Method, Proxy>,
    live: Memo<(usize, Fixed), Rc<Vec<bool>>>,
    apart: Memo<usize, bool>,
    pub callers: Rc<Callers<'a>>,
    pub bodies: Rc<Bodies<'a>>,
}

impl<'a> Facts<'a> {
    pub fn new(program: &'a Program) -> Facts<'a> {
        let managers = Rc::new(Managers::of(program));
        let templates = Templates::new(program, managers.clone());
        let library = Library::of(&program.index);
        let callers = Rc::new(Callers::new(program));
        let (sites, proxies) = (RefCell::default(), RefCell::default());
        let (live, apart) = (RefCell::default(), RefCell::default());
        let bodies = Rc::new(Bodies::new(program, callers.clone()));
        Facts {
            program,
            managers,
            templates,
            library,
            sites,
            proxies,
            live,
            apart,
            callers,
            bodies,
        }
    }

    /// What the proxy of an object of the class does when the method is called.
    pub fn proxy(&self, target: &str, name: &Arc<str>, desc: &Arc<str>) -> Proxy {
        let key = (target.to_string(), name.clone(), desc.clone());
        if let Some(known) = self.proxies.borrow().get(&key) {
            return known.clone();
        }
        let found = attributes::proxy(self.program, &self.library, target, name, desc);
        self.proxies.borrow_mut().insert(key, found.clone());
        found
    }

    pub fn manager(&self, proxy: &Proxy) -> Manager {
        proxy
            .attribute()
            .map_or(Manager::Unknown, |one| self.managers.named(&one.manager))
    }

    pub fn template(&self, flow: &MethodFlow, at: usize) -> Option<Template> {
        self.templates.called(flow, at)
    }

    pub fn site(&self, flow: &Rc<MethodFlow>, at: usize) -> Option<Rc<Site>> {
        if let Some(known) = self.sites.borrow().get(&(flow.id, at)) {
            return known.clone();
        }
        let found = flow.call(at).map(|call| {
            Rc::new(Site {
                call: call.clone(),
                kind: self.kind(flow, at, call),
            })
        });
        self.sites.borrow_mut().insert((flow.id, at), found.clone());
        found
    }

    fn kind(&self, flow: &Rc<MethodFlow>, at: usize, call: &Arc<Member>) -> Kind {
        if targets::is_template(self.program, call) {
            return Kind::Template(self.template(flow, at));
        }
        let body = match self.bodies.target(flow, at) {
            Target::Outside => return Kind::Library(targets::run_here(self.program, flow, at)),
            Target::Unclear => return Kind::Unclear,
            Target::One(body) => body,
        };
        let site = || Call {
            flow: flow.clone(),
            index: at,
            target: call.clone(),
        };
        let around = || self.proxy(body.owner_name(), &call.name, &call.desc);
        let written = if targets::direct(flow, at) {
            Proxy::Nothing
        } else {
            around()
        };
        let adds = !matches!(written, Proxy::Nothing) || targets::annotated(&body, targets::REPOSITORY);
        let proxied = adds && !targets::direct(flow, at) && starts::proxied(self.program, &site());
        let proxy = if proxied { written } else { Proxy::Nothing };
        if self.apart(&body) || matches!(proxy, Proxy::Unclear) || targets::elsewhere(self.program, flow, at) {
            return Kind::Unclear;
        }
        Kind::Body {
            body,
            proxied,
            proxy,
            handed: targets::handed_over(self.program, flow, at),
        }
    }

    /// Whether the method runs on another thread or in a transaction that it opens by hand.
    pub fn apart(&self, body: &MethodFlow) -> bool {
        let known = self.apart.borrow().get(&body.id).copied();
        known.unwrap_or_else(|| {
            let found = targets::asynchronous(body) || targets::by_hand(self.program, body);
            self.apart.borrow_mut().insert(body.id, found);
            found
        })
    }

    /// Which nodes of the method can run when the caller fixes these parameters.
    pub fn live(&self, flow: &MethodFlow, fixed: &Fixed) -> Rc<Vec<bool>> {
        let key = (flow.id, fixed.clone());
        if let Some(known) = self.live.borrow().get(&key) {
            return known.clone();
        }
        let found = Rc::new(super::constants::live(flow, fixed));
        self.live.borrow_mut().insert(key, found.clone());
        found
    }
}
