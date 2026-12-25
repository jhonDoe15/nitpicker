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
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

/// Whether the call at a node of a method does I/O, as the paging test of the loops asks.
pub type Io = Rc<dyn Fn(&Program, &MethodFlow, usize) -> bool>;

pub struct Program {
    pub index: Rc<ClassIndex>,
    pub kinds: Kinds,
    pub budget: Rc<Budget>,
    flows: RefCell<HashMap<String, Rc<MethodFlow>>>,
    uses: RefCell<HashMap<usize, Rc<Vec<Use>>>>,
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

impl Program {
    pub fn new(index: Rc<ClassIndex>, budget: Rc<Budget>) -> Program {
        let kinds = Kinds::new(index.clone());
        let io: Io = Rc::new(|_, _, _| false);
        let (flows, uses, summary_sites) = (RefCell::default(), RefCell::default(), OnceCell::new());
        Program {
            index,
            kinds,
            budget,
            flows,
            uses,
            io: RefCell::new(io),
            summary_sites,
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

    pub fn flow(&self, owner: &Arc<Loaded>, method: usize) -> Rc<MethodFlow> {
        let def = owner.method(method);
        let key = key(&owner.class.name, &def.name, &def.desc);
        if let Some(known) = self.flows.borrow().get(&key) {
            return known.clone();
        }
        let (name, external) = (
            self.display_name(owner, &def.name),
            self.index.is_external(&owner.class.name),
        );
        let id = self.flows.borrow().len();
        let flow = Rc::new(MethodFlow::new(
            id,
            owner.clone(),
            method,
            name,
            external,
            self.budget.clone(),
        ));
        self.flows.borrow_mut().insert(key, flow.clone());
        flow
    }

    fn display_name(&self, owner: &Arc<Loaded>, method: &str) -> String {
        let mut name = method.to_string();
        let mut kind = owner.class.name.to_string();
        let mut node = Some(owner);
        for _ in 0..12 {
            let Some(class) = node
                .map(|loaded| &loaded.class)
                .filter(|class| self.anonymous(&class.name))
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
            node = self.index.node(&kind);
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

    pub fn flow_by_key(&self, key: &str) -> Option<Rc<MethodFlow>> {
        self.flows.borrow().get(key).cloned()
    }

    /// The flow of a declared method that a rule reads the body of. The flows of the classes this view summarises
    /// exist already; those of the other dependency classes are made when a rule asks.
    pub fn body(&self, declaring: &Arc<Loaded>, method: usize) -> Option<Rc<MethodFlow>> {
        let def = declaring.method(method);
        if has_code(def) && self.index.imported(&declaring.class.name).is_some() {
            return Some(self.flow(declaring, method));
        }
        self.flow_by_key(&key(&declaring.class.name, &def.name, &def.desc))
    }

    /// The methods a rule starts from: those of the module's own named classes that a person wrote.
    pub fn entries(&self) -> Vec<Rc<MethodFlow>> {
        let mut found = Vec::new();
        for node in self.index.project_classes() {
            if self.anonymous(&node.class.name) || self.index.is_external(&node.class.name) {
                continue;
            }
            for (at, method) in node.class.methods.iter().enumerate() {
                let generated = method.access & (ACC_SYNTHETIC | ACC_BRIDGE) != 0;
                if has_code(method) && !generated && !method.name.contains("lambda$") {
                    found.push(self.flow(node, at));
                }
            }
        }
        found
    }

    /// Every method with code, classes in name order and methods in class-file order.
    pub fn all(&self) -> Vec<Rc<MethodFlow>> {
        let mut found = Vec::new();
        for node in self.index.project_classes() {
            let with_code = node
                .class
                .methods
                .iter()
                .enumerate()
                .filter(|(_, method)| has_code(method));
            found.extend(with_code.map(|(at, _)| self.flow(node, at)));
        }
        found
    }

    /// The methods with code that this view summarises itself, in the order of `all`: those of every class but the
    /// dependency classes whose summaries come from the module that compiled them.
    pub fn summarised(&self) -> Vec<Rc<MethodFlow>> {
        let mut found = Vec::new();
        for node in self.index.project_classes() {
            if self.index.imported(&node.class.name).is_some() {
                continue;
            }
            let with_code = node
                .class
                .methods
                .iter()
                .enumerate()
                .filter(|(_, method)| has_code(method));
            found.extend(with_code.map(|(at, _)| self.flow(node, at)));
        }
        found
    }

    /// Whether the method's class is summarised by the module that compiled it; no rule reports there.
    pub fn imported(&self, flow: &MethodFlow) -> bool {
        self.index.imported(flow.owner_name()).is_some()
    }

    /// Whether a project class is anonymous: its own entry of the `InnerClasses` attribute has no name.
    pub fn anonymous(&self, kind: &str) -> bool {
        let Some(node) = self.index.node(kind) else {
            return false;
        };
        let own = node.class.inner_classes.iter().find(|inner| &*inner.name == kind);
        own.is_some_and(|inner| inner.inner_name.is_none())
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
        let mut seen = HashSet::new();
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
