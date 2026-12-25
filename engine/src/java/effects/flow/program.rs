//! `flow/Program.java`: the methods of one module view, with their lambdas and loops.
use super::functions::{self, Functions};
use super::lambdas::{self, Use};
use super::loops::{self, Loop};
use super::method::{Budget, MethodFlow};
use crate::java::bytecode::class::{ACC_STATIC, Method};
use crate::java::bytecode::code::opcodes::{IALOAD, SALOAD};
use crate::java::effects::classes::index::{
    ACC_ABSTRACT, ACC_BRIDGE, ACC_FINAL, ACC_PRIVATE, ACC_SYNTHETIC, ClassIndex,
};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::kinds::Kinds;
use crate::java::effects::kinds::sites::CallSites;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::{OnceCell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

/// Whether the call at a node of a method does I/O, as the paging test of the loops asks.
pub type Io = Rc<dyn Fn(&Program, &MethodFlow, usize) -> bool>;

/// Methods with code, kept once worked out: the classes of a view do not change.
type Flows = OnceCell<Rc<[Rc<MethodFlow>]>>;

pub struct Program {
    pub index: Rc<ClassIndex>,
    pub kinds: Kinds,
    pub budget: Rc<Budget>,
    /// By the address of the class, which the index holds, and the position of the method.
    flows: RefCell<FxHashMap<(usize, usize), Rc<MethodFlow>>>,
    every: Flows,
    own: Flows,
    written: Flows,
    uses: RefCell<FxHashMap<usize, Rc<Vec<Use>>>>,
    io: RefCell<Io>,
    /// The call sites the summaries go over, by method; see `kinds::summaries`.
    pub summary_sites: OnceCell<Rc<CallSites>>,
    functions: OnceCell<Functions>,
}

/// `Program.key`.
pub fn key(owner: &str, name: &str, desc: &str) -> String {
    format!("{owner}.{name}{desc}")
}

fn has_code(method: &Method) -> bool {
    method.code.as_ref().is_some_and(|code| !code.nodes.is_empty())
}

/// `Program.isAbstract`.
pub fn is_abstract(method: &Method) -> bool {
    method.access & ACC_ABSTRACT != 0 || !has_code(method)
}

/// Java's `String.split("\\$")`: no empty strings at the end.
fn dollar_parts(name: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = name.split('$').collect();
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    parts
}

fn place(owner: &Arc<Loaded>, method: usize) -> (usize, usize) {
    (Arc::as_ptr(owner) as usize, method)
}

/// Whether a project class is anonymous: its own entry of the `InnerClasses` attribute has no name.
fn anonymous(index: &ClassIndex, kind: &str) -> bool {
    let Some(node) = index.node(kind) else {
        return false;
    };
    let own = node.class.inner_classes.iter().find(|inner| &*inner.name == kind);
    own.is_some_and(|inner| inner.inner_name.is_none())
}

/// The name a report gives a method; see `MethodFlow::name`.
pub(super) fn display_name(index: &ClassIndex, owner: &Loaded, method: &str) -> String {
    let mut name = method.to_string();
    let mut kind = owner.class.name.to_string();
    let mut node = Some(owner);
    for _ in 0..12 {
        let Some(class) = node
            .map(|loaded| &loaded.class)
            .filter(|class| anonymous(index, &class.name))
        else {
            break;
        };
        name = class.outer_method.as_deref().map_or(name, String::from);
        let enclosing = class
            .name
            .rfind('$')
            .filter(|dollar| *dollar > 0)
            .map_or(&*class.name, |dollar| &class.name[..dollar]);
        kind = class.outer_class.as_deref().unwrap_or(enclosing).to_string();
        node = index.node(&kind).map(|node| &**node);
    }
    if name.starts_with("lambda$") {
        let parts = dollar_parts(&name);
        name = parts.get(1).map_or(name.clone(), |part| part.to_string());
    }
    for marker in ["$lambda", "$default", "$suspendImpl"] {
        if let Some(at) = name.find(marker).filter(|at| *at > 0) {
            name.truncate(at);
        }
    }
    format!(
        "{}.{name}",
        kind[kind.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', ".")
    )
}

impl Program {
    pub fn new(index: Rc<ClassIndex>, budget: Rc<Budget>) -> Program {
        let kinds = Kinds::new(index.clone());
        let io: Io = Rc::new(|_, _, _| false);
        Program {
            index,
            kinds,
            budget,
            flows: RefCell::default(),
            every: OnceCell::new(),
            own: OnceCell::new(),
            written: OnceCell::new(),
            uses: RefCell::default(),
            io: RefCell::new(io),
            summary_sites: OnceCell::new(),
            functions: OnceCell::new(),
        }
    }

    /// The lambdas and method references of the view, by the name of the interface method they implement.
    pub fn functions(&self) -> &Functions {
        self.functions.get_or_init(|| functions::of(self))
    }

    /// `Program.io`: sets the test the paging loops use from here on; loops found earlier keep their answer.
    pub fn set_io(&self, test: Io) {
        *self.io.borrow_mut() = test;
    }

    /// The flow of a method of a class of the index.
    pub fn flow(&self, owner: &Arc<Loaded>, method: usize) -> Rc<MethodFlow> {
        if let Some(known) = self.known(owner, method) {
            return known;
        }
        let id = self.flows.borrow().len();
        let flow = MethodFlow::new(id, owner.clone(), method, self.index.clone(), self.budget.clone());
        let flow = Rc::new(flow);
        self.flows.borrow_mut().insert(place(owner, method), flow.clone());
        flow
    }

    /// The flow when a rule asked for it before.
    fn known(&self, owner: &Arc<Loaded>, method: usize) -> Option<Rc<MethodFlow>> {
        self.flows.borrow().get(&place(owner, method)).cloned()
    }

    pub fn flow_by_key(&self, key: &str) -> Option<Rc<MethodFlow>> {
        let (owner, method) = key.split_once('.')?;
        let (name, desc) = method.split_at(method.rfind('(')?);
        let (owner, method) = self.index.declared(owner, name, desc)?;
        self.known(&owner, method)
    }

    /// The flow of a declared method that a rule reads the body of. The flows of the classes this view summarises
    /// exist already; those of the other dependency classes are made when a rule asks.
    pub fn body(&self, declaring: &Arc<Loaded>, method: usize) -> Option<Rc<MethodFlow>> {
        let def = declaring.method(method);
        if has_code(def) && self.index.imported(&declaring.class.name).is_some() {
            return Some(self.flow(declaring, method));
        }
        self.known(declaring, method)
    }

    /// The methods a rule starts from: those of the module's own named classes that a person wrote.
    pub fn entries(&self) -> Rc<[Rc<MethodFlow>]> {
        let class = |node: &Loaded| !self.anonymous(&node.class.name) && !self.index.is_external(&node.class.name);
        let method =
            |method: &Method| method.access & (ACC_SYNTHETIC | ACC_BRIDGE) == 0 && !method.name.contains("lambda$");
        self.kept(&self.written, class, method)
    }

    /// Every method with code, classes in name order and methods in class-file order.
    pub fn all(&self) -> Rc<[Rc<MethodFlow>]> {
        self.kept(&self.every, |_| true, |_| true)
    }

    /// The methods with code that this view summarises itself, in the order of `all`: those of every class but the
    /// dependency classes whose summaries come from the module that compiled them.
    pub fn summarised(&self) -> Rc<[Rc<MethodFlow>]> {
        let class = |node: &Loaded| self.index.imported(&node.class.name).is_none();
        self.kept(&self.own, class, |_| true)
    }

    fn kept(
        &self,
        flows: &Flows,
        class: impl Fn(&Loaded) -> bool,
        method: impl Fn(&Method) -> bool,
    ) -> Rc<[Rc<MethodFlow>]> {
        let find = || {
            let mut found = Vec::new();
            for node in self.index.project_classes().iter().filter(|node| class(node)) {
                let methods = node.class.methods.iter().enumerate();
                let wanted = methods.filter(|(_, def)| has_code(def) && method(def));
                found.extend(wanted.map(|(at, _)| self.flow(node, at)));
            }
            found.into()
        };
        flows.get_or_init(find).clone()
    }

    /// Whether the method's class is summarised by the module that compiled it; no rule reports there.
    pub fn imported(&self, flow: &MethodFlow) -> bool {
        self.index.imported(flow.owner_name()).is_some()
    }

    /// Whether a project class is anonymous: its own entry of the `InnerClasses` attribute has no name.
    pub fn anonymous(&self, kind: &str) -> bool {
        anonymous(&self.index, kind)
    }

    pub fn bodies(&self, node: &Arc<Loaded>) -> Vec<Rc<MethodFlow>> {
        let body = |(_, method): &(usize, &Method)| {
            let special = method.name.starts_with('<') || method.access & ACC_BRIDGE != 0;
            !special && has_code(method)
        };
        node.class
            .methods
            .iter()
            .enumerate()
            .filter(body)
            .map(|(at, _)| self.flow(node, at))
            .collect()
    }

    pub fn lambdas(&self, flow: &MethodFlow) -> Rc<Vec<Use>> {
        if let Some(known) = self.uses.borrow().get(&flow.id) {
            return known.clone();
        }
        let found = Rc::new(lambdas::of(self, flow));
        self.uses.borrow_mut().insert(flow.id, found.clone());
        found
    }

    pub fn loops(&self, flow: &MethodFlow) -> Rc<[Loop]> {
        if let Some(known) = flow.loops.get() {
            return known.clone();
        }
        let io = self.io.borrow().clone();
        let found: Vec<Loop> = match flow.analyzed() {
            true => {
                let (element, fixed) = (
                    |at: usize| self.element(flow, at),
                    |at: usize| self.from_fixed(flow, at),
                );
                let bound = |at: usize| self.fixed_exit(flow, at);
                loops::find(flow, [&|index| io(self, flow, index), &element, &fixed, &bound])
            }
            false => Vec::new(),
        };
        flow.loops.get_or_init(|| found.into()).clone()
    }

    /// Whether the node takes one element out of a collection: an array load, `Iterator.next`, `List.get`, or the
    /// key or value of a map entry.
    pub fn element(&self, flow: &MethodFlow, at: usize) -> bool {
        if (i32::from(IALOAD)..=i32::from(SALOAD)).contains(&flow.opcode(at)) {
            return true;
        }
        let Some(call) = flow.call(at) else { return false };
        let below = |target: &str| self.index.is_subtype(&call.owner, target);
        match &*call.name {
            "next" => below("java/util/Iterator"),
            "get" => below("java/util/List"),
            "getKey" | "getValue" => below("java/util/Map$Entry"),
            _ => false,
        }
    }

    /// The method a call resolves to: the first project class from `owner` upwards (breadth first, superclass
    /// before interfaces) that declares it.
    pub fn declaration(&self, owner: &str, name: &str, desc: &str) -> Option<(Arc<Loaded>, usize)> {
        let mut seen = FxHashSet::default();
        let mut queue: VecDeque<Arc<str>> = VecDeque::from([Arc::from(owner)]);
        while let Some(kind) = queue.pop_front() {
            let Some(node) = self.index.node(&kind) else { continue };
            if !seen.insert(kind.clone()) {
                continue;
            }
            if let Some(found) = self.index.declared(&kind, name, desc) {
                return Some(found);
            }
            queue.extend(node.class.super_name.iter().chain(&node.class.interfaces).cloned());
        }
        None
    }

    /// Whether a class below `owner` has a body of its own for the method.
    pub fn replaced(&self, owner: &str, name: &str, desc: &str) -> bool {
        if self.sealed(owner, name, desc) {
            return false;
        }
        let Some((declaring, _)) = self.declaration(owner, name, desc) else {
            return false;
        };
        self.index.implementations(owner).iter().any(|class| {
            let run = self.declaration(&class.class.name, name, desc);
            run.is_some_and(|(other, _)| other.class.name != declaring.class.name)
        })
    }

    /// Whether a call to the method runs the body it resolves to whatever the receiver is: the declaration is
    /// `static`, `private`, `final` or a constructor, or its class is `final`. Any other method may be overridden
    /// by a class this view does not see.
    pub fn sealed(&self, owner: &str, name: &str, desc: &str) -> bool {
        let Some((declaring, method)) = self.declaration(owner, name, desc) else {
            return false;
        };
        let closed = declaring.method(method).access & (ACC_STATIC | ACC_PRIVATE | ACC_FINAL) != 0;
        name == "<init>" || closed || declaring.class.access & ACC_FINAL != 0
    }
}
