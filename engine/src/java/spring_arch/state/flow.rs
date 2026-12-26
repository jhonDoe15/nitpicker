//! `state/flow/Flow.java`, and `MethodFlow.java`: the value the frame analysis tracks for each slot
//! (what request data it carries, `taint`, and what object it is, `alias`), and what one method does with them.
pub mod aliases;

use super::super::super::bytecode::analysis::Value;
use super::super::super::bytecode::class::{ACC_STATIC, Method};
use super::super::super::bytecode::pool::Member;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

pub const SELF: &str = "self";
pub const ARG: &str = "arg:";
pub const FIELD: &str = "field:";
pub const STATIC: &str = "static:";
pub const NEW: &str = "new:";
pub const LAMBDA: &str = "lambda:";
pub const SOURCE: &str = "source:";
pub const OUTER: &str = "outer:";
pub const HELD: &str = "held:";
/// An object reached through a static field (a field or a getter of a static singleton): a keyed store into it is
/// reported, any other write to it is the singleton's own business.
pub const SINGLETON: &str = "singleton:";

pub type Id = Rc<str>;
pub type Ids = BTreeSet<Id>;

pub fn id(text: impl Into<String>) -> Id {
    Rc::from(text.into())
}

#[derive(Debug, Default, PartialEq)]
pub struct Sets {
    pub taint: Ids,
    pub alias: Ids,
}

/// `Flow`: the size in slots, the request data the value carries and the objects it may be.
#[derive(Debug, Clone)]
pub struct Flow {
    pub size: u8,
    pub sets: Rc<Sets>,
}

impl PartialEq for Flow {
    fn eq(&self, other: &Flow) -> bool {
        self.size == other.size && (Rc::ptr_eq(&self.sets, &other.sets) || self.sets == other.sets)
    }
}

impl Value for Flow {
    fn size(&self) -> u8 {
        self.size
    }
}

impl Flow {
    pub fn new(size: u8, taint: Ids, alias: Ids) -> Flow {
        Flow {
            size,
            sets: Rc::new(Sets { taint, alias }),
        }
    }

    pub fn of(size: u8) -> Flow {
        Flow::new(if size == 2 { 2 } else { 1 }, Ids::new(), Ids::new())
    }

    pub fn tainted(size: u8, taint: Ids) -> Flow {
        Flow::new(size, taint, Ids::new())
    }

    pub fn taint(&self) -> &Ids {
        &self.sets.taint
    }

    pub fn alias(&self) -> &Ids {
        &self.sets.alias
    }

    pub fn merge(&self, other: &Flow) -> Flow {
        if self.size != other.size {
            return Flow::of(1);
        }
        if self == other {
            return self.clone();
        }
        let taint = self.taint().union(other.taint()).cloned().collect();
        let alias = self.alias().union(other.alias()).cloned().collect();
        Flow::new(self.size, taint, alias)
    }
}

/// `MethodFlow.Store`: a write of `values` into `targets`; `op` names it in the finding. `keys` is what the key of a
/// keyed map write (`put`, `compute`, ...) carries.
#[derive(Debug)]
pub struct Store {
    pub targets: Ids,
    pub values: Ids,
    pub keys: Ids,
    pub op: String,
}

/// The method a call names, and whether a subclass's own version can run instead.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target {
    pub owner: Arc<str>,
    pub name: Arc<str>,
    pub desc: Arc<str>,
    pub dispatch: bool,
}

impl Target {
    pub fn new(member: &Member, dispatch: bool) -> Target {
        Target {
            owner: member.owner.clone(),
            name: member.name.clone(),
            desc: member.desc.clone(),
            dispatch,
        }
    }
}

/// `MethodFlow.Call`: a call into a project method (or a lambda made from one), with the taint and the aliases of
/// each argument over every pass of the analysis.
#[derive(Debug)]
pub struct Call {
    pub target: Target,
    pub taint: Vec<Ids>,
    pub alias: Vec<Ids>,
}

impl Call {
    pub fn new(target: Target) -> Call {
        Call {
            target,
            taint: Vec::new(),
            alias: Vec::new(),
        }
    }

    fn add(&mut self, arguments: &[Flow]) {
        for (index, argument) in arguments.iter().enumerate() {
            if self.taint.len() <= index {
                self.taint.push(Ids::new());
                self.alias.push(Ids::new());
            }
            self.taint[index].extend(argument.taint().iter().cloned());
            self.alias[index].extend(argument.alias().iter().cloned());
        }
    }
}

/// `MethodFlow.Feed`: values handed to a call together with lambdas.
#[derive(Debug, Default)]
pub struct Feed {
    pub lambdas: Ids,
    pub values: Ids,
}

#[derive(Debug)]
pub struct MethodFlow {
    pub owner: String,
    pub name: String,
    pub desc: String,
    pub instance: bool,
    pub arguments: usize,
    pub argument_names: Vec<String>,
    pub stores: BTreeMap<String, Store>,
    pub calls: BTreeMap<usize, Call>,
    pub lambdas: BTreeMap<String, Call>,
    pub feeds: BTreeMap<usize, Feed>,
    pub sources: Ids,
    pub returns: Ids,
    pub return_sources: Ids,
    pub holds_state: Cell<bool>,
    pub sets_up: Cell<bool>,
}

impl MethodFlow {
    pub fn new(owner: &str, method: &Method, argument_names: Vec<String>) -> MethodFlow {
        MethodFlow {
            owner: owner.to_string(),
            name: method.name.to_string(),
            desc: method.desc.to_string(),
            instance: method.access & ACC_STATIC == 0,
            arguments: argument_names.len(),
            argument_names,
            stores: BTreeMap::new(),
            calls: BTreeMap::new(),
            lambdas: BTreeMap::new(),
            feeds: BTreeMap::new(),
            sources: Ids::new(),
            returns: Ids::new(),
            return_sources: Ids::new(),
            holds_state: Cell::new(false),
            sets_up: Cell::new(false),
        }
    }

    pub fn key(&self) -> String {
        format!("{}.{}{}", self.owner, self.name, self.desc)
    }

    pub fn store(&mut self, key: String, op: &str, targets: &Ids, values: &Ids) {
        let store = self.stores.entry(key).or_insert_with(|| Store {
            targets: Ids::new(),
            values: Ids::new(),
            keys: Ids::new(),
            op: op.to_string(),
        });
        store.targets.extend(targets.iter().cloned());
        store.values.extend(values.iter().cloned());
    }

    pub fn keyed_by(&mut self, key: &str, keys: Ids) {
        if let Some(store) = self.stores.get_mut(key) {
            store.keys.extend(keys);
        }
    }

    pub fn call(&mut self, index: usize, call: Call, arguments: &[Flow]) {
        self.calls.entry(index).or_insert(call).add(arguments);
    }

    pub fn lambda(&mut self, id: String, call: Call, captured: &[Flow]) {
        self.lambdas.entry(id).or_insert(call).add(captured);
    }

    pub fn feed(&mut self, index: usize, lambdas: &Ids, values: &Ids) {
        let feed = self.feeds.entry(index).or_default();
        feed.lambdas.extend(lambdas.iter().cloned());
        feed.values.extend(values.iter().cloned());
    }

    /// `Summaries.calls`: the calls, then the lambdas.
    pub fn all_calls(&self) -> impl Iterator<Item = &Call> {
        self.calls.values().chain(self.lambdas.values())
    }
}
