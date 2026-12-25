mod calls;
mod library;
mod nodes;
mod objects;
pub mod owners;
pub mod scopes;

use super::data::entities::Tables;
use super::data::mappers::Builder;
use super::data::{Change, Created, Hold, Read};
use super::judge::settings::{Level, Settings};
use super::judge::{Finding, Reason};
use super::values::Value;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::reach;
use crate::java::effects::races::repositories::Repositories;
use owners::{Owner, Owners};
use rustc_hash::{FxHashMap, FxHashSet};
use scopes::Transaction;
use scopes::aspects::Guards;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

type Targets = RefCell<FxHashMap<*const Member, (Arc<Member>, Option<Rc<MethodFlow>>)>>;

pub struct World<'a> {
    pub program: &'a Program,
    pub tables: Tables<'a>,
    pub repositories: Repositories<'a>,
    pub settings: Settings,
    pub levels_in_code: bool,
    pub guards: Guards,
    pub owners: Owners,
    pub woven: bool,
    pub after: RefCell<FxHashMap<(usize, usize), Rc<Vec<bool>>>>,
    pub targets: Targets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Site {
    pub frame: usize,
    pub index: usize,
}

pub(super) struct Frame {
    pub flow: Rc<MethodFlow>,
    pub caller: Option<Site>,
    pub this: Value,
    slots: FxHashMap<u32, Value>,
    values: Vec<Option<Value>>,
    returned: Vec<Value>,
}

#[derive(Clone, Default)]
pub(super) struct Context {
    pub transaction: Option<usize>,
    pub ignored: Option<Reason>,
    pub hidden: bool,
}

#[derive(Clone)]
pub(super) enum Function {
    Body { flow: Rc<MethodFlow>, captured: Vec<Value> },
    Reference { member: Arc<Member>, captured: Vec<Value> },
}

struct Kept {
    value: Value,
    at: Site,
}

pub struct Walk<'a> {
    pub(super) world: &'a World<'a>,
    pub(super) frames: Vec<Frame>,
    active: Vec<usize>,
    pub now: Site,
    pub(super) context: Context,
    pub(super) held: usize,
    pub(super) locked: bool,
    pub(super) transactions: Vec<Transaction>,
    pub(super) reads: Vec<Read>,
    pub(super) holds: Vec<Hold>,
    pub(super) created: Vec<Created>,
    pub(super) changes: Vec<Change>,
    heap: FxHashMap<(Value, Arc<str>), Vec<Kept>>,
    lists: FxHashMap<Value, Vec<Value>>,
    rewritten: FxHashSet<Value>,
    made: Vec<Option<Arc<str>>>,
    functions: Vec<Function>,
    pub(super) builders: FxHashMap<Value, Builder>,
    pub(super) templates: FxHashMap<Value, Level>,
    pub found: Vec<Finding>,
    pub written: FxHashSet<String>,
    steps: usize,
    until: Until,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Until {
    NothingToFind,
    TheEnd,
}

const MOST_STEPS: usize = 60_000;

impl<'a> Walk<'a> {
    pub fn of(world: &'a World<'a>, root: &Rc<MethodFlow>, until: Until) -> Walk<'a> {
        let mut walk = Walk {
            world,
            frames: Vec::new(),
            active: Vec::new(),
            now: Site { frame: 0, index: 0 },
            context: Context::default(),
            held: 0,
            locked: false,
            transactions: Vec::new(),
            reads: Vec::new(),
            holds: Vec::new(),
            created: Vec::new(),
            changes: Vec::new(),
            heap: FxHashMap::default(),
            lists: FxHashMap::default(),
            rewritten: FxHashSet::default(),
            made: Vec::new(),
            functions: Vec::new(),
            builders: FxHashMap::default(),
            templates: FxHashMap::default(),
            found: Vec::new(),
            written: FxHashSet::default(),
            steps: 0,
            until,
        };
        let parameters = (0..=root.parameter_slot(usize::MAX)).map(Value::Parameter);
        let slots = parameters
            .enumerate()
            .map(|(slot, value)| (slot as u32, value))
            .collect();
        walk.enter(root, slots, Value::Parameter(0), None, true);
        if walk.steps > MOST_STEPS {
            walk.found.clear();
        }
        walk
    }

    pub(super) fn program(&self) -> &'a Program {
        self.world.program
    }

    pub(super) fn owner(&self, member: &Member) -> Owner {
        self.world.owners.of(&self.program().index, &member.owner)
    }

    pub fn has_nothing_to_find(&self) -> bool {
        self.until == Until::NothingToFind && self.locked && self.found.is_empty()
    }

    pub(super) fn guarded(&self) -> bool {
        self.locked || self.held > 0 || self.context.hidden
    }

    pub fn callers(&self, site: Site) -> Vec<Site> {
        let mut found = vec![site];
        let mut at = site;
        while let Some(caller) = self.frames[at.frame].caller {
            found.push(caller);
            at = caller;
        }
        found
    }

    pub(super) fn meeting(&self, first: Site, second: Site) -> Option<(Site, Site)> {
        let others = self.callers(second);
        self.callers(first).into_iter().find_map(|one| {
            others
                .iter()
                .find(|other| other.frame == one.frame)
                .map(|other| (one, *other))
        })
    }

    pub(super) fn always(&self, first: Site, then: Site) -> bool {
        let Some((from, to)) = self.meeting(first, then) else {
            return false;
        };
        reach::always(&self.frames[from.frame].flow, from.index, to.index)
    }

    pub(super) fn leads(&self, first: Site, second: Site) -> bool {
        let Some((from, to)) = self.meeting(first, second) else {
            return false;
        };
        if from.index == to.index {
            return true;
        }
        let flow = &self.frames[from.frame].flow;
        let key = (flow.id, from.index);
        let known = self.world.after.borrow().get(&key).cloned();
        let after = known.unwrap_or_else(|| {
            let found = Rc::new(reach::after(flow, from.index, false));
            self.world.after.borrow_mut().insert(key, found.clone());
            found
        });
        after.get(to.index).copied().unwrap_or(false)
    }

    pub(super) fn make(&mut self, class: Option<&str>) -> Value {
        self.made.push(class.map(Arc::from));
        Value::Made(self.made.len() - 1)
    }

    pub(super) fn class_made(&self, value: &Value) -> Option<Arc<str>> {
        let Value::Made(at) = value else { return None };
        self.made[*at].clone()
    }

    pub(super) fn function(&self, value: &Value) -> Option<&Function> {
        let Value::Function(at) = value else { return None };
        self.functions.get(*at)
    }

    fn add_function(&mut self, function: Function) -> Value {
        self.functions.push(function);
        Value::Function(self.functions.len() - 1)
    }
}
