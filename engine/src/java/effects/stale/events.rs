//! What a method does to the persistence context, call by call: the entities it loads, the updates it runs past the
//! context, and the calls that empty it. What a project method does counts at the call to it.
use super::bulk::{Bulks, Update};
use super::keys::{self, Key};
use super::value::{self, Fields, Follower, Seen, Start};
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::races::repositories::Repositories;
use crate::java::effects::rows::Rows;
use crate::java::effects::scopes::TRANSACTIONAL;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const DEPTH: usize = 3;
const CONTEXTS: &[&str] = &[
    "jakarta/persistence/EntityManager",
    "javax/persistence/EntityManager",
    "org/hibernate/SharedSessionContract",
    "org/springframework/data/jpa/repository/support/JpaContext",
];
const FORGETS: &[&str] = &["clear", "detach", "evict", "refresh", "remove", "close"];
const HINTS: &str = "Lorg/springframework/data/jpa/repository/QueryHints;";
const OPERATIONS: &str = "org/springframework/transaction/support/TransactionOperations";
/// The answer may come from elsewhere, or later, or from another persistence context.
const ELSEWHERE: &[&str] = &[
    "Lorg/springframework/scheduling/annotation/Async;",
    "Lorg/springframework/cache/annotation/Cacheable;",
];
const SHARED: &[&str] = &["REQUIRED", "MANDATORY", JOINED];
/// Joins a running transaction and opens none.
const JOINED: &str = "SUPPORTS";
const APART: &str = "REQUIRES_NEW";

#[derive(Debug, Clone)]
pub struct Load {
    pub at: usize,
    pub entity: String,
    pub id: Option<Key>,
    pub label: String,
    pub seen: Seen,
}

/// The persistence context an update runs in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Form {
    Shared,
    /// A transaction template joins the running transaction unless it was told otherwise elsewhere.
    Callback,
    Apart,
}

impl Form {
    pub fn text(self) -> &'static str {
        match self {
            Form::Shared => "shared",
            Form::Callback => "callback",
            Form::Apart => "apart",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Bulk {
    pub at: usize,
    pub update: Update,
    pub id: Key,
    pub label: String,
    pub form: Form,
}

#[derive(Debug, Default)]
pub struct Events {
    pub loads: Vec<Load>,
    pub bulks: Vec<Bulk>,
    pub clears: Vec<usize>,
}

/// Whether the method opens a transaction, or joins one.
pub fn opens(program: &Program, owner: &impl Annotated, method: &Method) -> bool {
    propagation(program, owner, method)
        .is_none_or(|value| value != JOINED && (SHARED.contains(&&*value) || value == APART))
}

/// The propagation written on the method or its class, directly or on an annotation that carries `@Transactional`.
fn propagation(program: &Program, owner: &impl Annotated, method: &Method) -> Option<String> {
    let written = |found: Option<&Annotation>| {
        let value = annotations::enum_value(found, "propagation").or_else(|| annotations::enum_value(found, "value"));
        value.map(ToString::to_string)
    };
    let carried = |annotation: &Annotation| {
        let header = program.index.library(annotations::internal_name(&annotation.desc))?;
        header
            .class()?
            .any_annotation(TRANSACTIONAL)
            .map(|found| written(Some(found)))
    };
    let on_method = method.any_annotation(TRANSACTIONAL).map(|found| written(Some(found)));
    let on_method = on_method.or_else(|| method.annotations().find_map(carried));
    let on_owner = || owner.any_annotation(TRANSACTIONAL).map(|found| written(Some(found)));
    on_method
        .or_else(on_owner)
        .or_else(|| owner.annotations().find_map(carried))
        .flatten()
}

pub struct Finder<'a> {
    program: &'a Program,
    bulks: Bulks<'a>,
    rows: Rows<'a>,
    repositories: Repositories<'a>,
    follower: Follower<'a>,
    /// What a method does, by the method and how many calls away it is.
    known: RefCell<HashMap<(usize, usize), Rc<Events>>>,
}

impl<'a> Finder<'a> {
    pub fn new(program: &'a Program, bulks: Bulks<'a>) -> Finder<'a> {
        let (rows, repositories) = (Rows::new(program), Repositories::new(program));
        Finder {
            program,
            bulks,
            rows,
            repositories,
            follower: Follower::new(program),
            known: RefCell::default(),
        }
    }

    pub fn is_id(&self, entity: &str, getter: &str) -> bool {
        let mut letters = getter.strip_prefix("get").unwrap_or(getter).chars();
        let property = letters
            .next()
            .map(|first| format!("{}{}", first.to_lowercase(), letters.as_str()));
        property.is_some_and(|property| self.bulks.is_id(entity, &property))
    }

    pub fn of(&self, flow: &MethodFlow) -> Rc<Events> {
        self.within(flow, 0)
    }

    fn within(&self, flow: &MethodFlow, depth: usize) -> Rc<Events> {
        if let Some(known) = self.known.borrow().get(&(flow.id, depth)) {
            return known.clone();
        }
        let mut events = Events::default();
        if !flow.analyzed() || depth > DEPTH {
            return Rc::new(events);
        }
        for index in 0..flow.len() {
            let Some(call) = flow.call(index).filter(|_| flow.reached(index)).cloned() else {
                continue;
            };
            if self.forgets(&call) {
                events.clears.push(index);
            }
            let body = value::target(self.program, &call).filter(|body| body.id != flow.id);
            if let Some(body) = body {
                self.lift(flow, index, &body, depth, &mut events);
            } else if let Some(repository) = self.repositories.receiver(flow, index) {
                self.repository_call(flow, index, &call, &repository, &mut events);
            } else if self.program.index.is_subtype(&call.owner, OPERATIONS) {
                self.callback(flow, index, depth, &mut events);
            }
        }
        let events = Rc::new(events);
        self.known.borrow_mut().insert((flow.id, depth), events.clone());
        events
    }

    fn forgets(&self, call: &Member) -> bool {
        FORGETS.contains(&&*call.name) && self.program.index.is_subtype_of_any(&call.owner, CONTEXTS)
            || self.bulks.clears(call)
    }

    fn key(&self, flow: &MethodFlow, call: usize, argument: usize) -> Option<Key> {
        keys::of(self.program, flow, flow.argument(call, argument))
    }

    fn repository_call(&self, flow: &MethodFlow, at: usize, call: &Member, repository: &str, events: &mut Events) {
        let entity = self.repositories.entity(repository);
        let label = summaries::label(&call.owner, &call.name, &call.desc);
        if let Some(update) = self.bulks.update(call, entity.as_deref()) {
            if let Some(id) = self.key(flow, at, update.argument) {
                events.bulks.push(Bulk {
                    at,
                    update,
                    id,
                    label,
                    form: Form::Shared,
                });
            }
            return;
        }
        let kotlin = flow.is(at, INVOKESTATIC);
        if !self.rows.finder(call) || !(kotlin || self.rows.single(call)) || self.reads_again(call, repository) {
            return;
        }
        let loaded = if kotlin {
            entity
        } else {
            self.rows.entity_of(call).map(|found| found.class.name.to_string())
        };
        let persistent = |name: &String| {
            self.program
                .index
                .node(name)
                .is_some_and(|node| self.rows.persistent(node))
        };
        if let Some(entity) = loaded.filter(persistent) {
            let by_id = self.by_id(call, &entity);
            let id = by_id.then(|| self.key(flow, at, usize::from(kotlin))).flatten();
            let seen = self.follower.follow(flow, Start::Made(at));
            events.loads.push(Load {
                at,
                entity,
                id,
                label,
                seen,
            });
        }
    }

    /// A finder that locks the row or carries hints may read the row's values again, and one with a cache or a
    /// transaction of its own does not answer from this context.
    fn reads_again(&self, call: &Member, repository: &str) -> bool {
        let found = self.program.declaration(&call.owner, &call.name, &call.desc);
        let elsewhere = found.is_some_and(|(owner, method)| {
            let method = owner.method(method);
            let own = method
                .annotation(HINTS)
                .or_else(|| method.any_annotation(ELSEWHERE))
                .is_some();
            own || propagation(self.program, &owner.class, method).is_some_and(|value| !SHARED.contains(&&*value))
        });
        elsewhere || self.repositories.locked(call, repository)
    }

    /// Whether the finder's first condition is that the identifier is its first argument: `findById`,
    /// `findByIdOrNull`, `findByIdAndOpenTrue`.
    fn by_id(&self, call: &Member, entity: &str) -> bool {
        if &*call.name == "findByIdOrNull" {
            return true;
        }
        let Some((_, conditions)) = call.name.split_once("By") else {
            return false;
        };
        let either = |rest: &str| {
            let after = |(at, _): (usize, &str)| rest[at + 2..].starts_with(|next: char| next.is_ascii_uppercase());
            rest.match_indices("Or").any(after)
        };
        let first = conditions.split_once("And").map_or(conditions, |(first, _)| first);
        !either(conditions) && !first.is_empty() && self.is_id(entity, first)
    }

    /// The updates a callback of a transaction template runs. A clear in there empties this context as well, when the
    /// callback joins the transaction.
    fn callback(&self, flow: &MethodFlow, at: usize, depth: usize, events: &mut Events) {
        for made in self
            .program
            .lambdas(flow)
            .iter()
            .filter(|made| made.consumer == Some(at))
        {
            let [body] = &made.bodies[..] else { continue };
            let passed = flow.operands(made.index);
            let inner = self.within(body, depth + 1);
            if !inner.clears.is_empty() || inner.bulks.iter().any(|bulk| bulk.update.clears) {
                events.clears.push(at);
                continue;
            }
            for bulk in &inner.bulks {
                let outer = |slot: u32| {
                    let position = (0..made.captured).find(|position| value::slot(body, *position) == slot)?;
                    keys::of(self.program, flow, passed.get(position).copied())
                };
                if let Some(id) = bulk.id.lifted(&outer) {
                    events.bulks.push(Bulk {
                        at,
                        id,
                        form: Form::Callback,
                        ..bulk.clone()
                    });
                }
            }
        }
    }

    fn lift(&self, flow: &MethodFlow, at: usize, body: &MethodFlow, depth: usize, events: &mut Events) {
        let (owner, method) = (&body.owner.class, body.def());
        let proxied = owner.name != flow.owner.class.name;
        let own = propagation(self.program, owner, method).filter(|value| proxied && !SHARED.contains(&&**value));
        let new = own.as_ref().is_some_and(|value| value == APART);
        if own.is_some() && !new || proxied && method.any_annotation(ELSEWHERE).is_some() {
            return;
        }
        let inner = self.within(body, depth + 1);
        if !new && !inner.clears.is_empty() {
            return events.clears.push(at);
        }
        let operands = flow.operands(at);
        let outer = |slot: u32| {
            let position = (0..operands.len()).find(|position| value::slot(body, *position) == slot)?;
            keys::of(self.program, flow, Some(operands[position]))
        };
        for load in inner.loads.iter().filter(|_| !new) {
            let id = load.id.as_ref().and_then(|id| id.lifted(&outer));
            events.loads.push(Load {
                at,
                id,
                seen: self.handed_back(flow, at, &load.seen),
                ..load.clone()
            });
        }
        for bulk in &inner.bulks {
            if let Some(id) = bulk.id.lifted(&outer) {
                let form = if new { Form::Apart } else { bulk.form };
                events.bulks.push(Bulk {
                    at,
                    id,
                    form,
                    ..bulk.clone()
                });
            }
        }
    }

    /// What the code does with an entity a helper loads: in the helper, and with what the helper returns.
    fn handed_back(&self, flow: &MethodFlow, at: usize, inner: &Seen) -> Seen {
        let mut seen = Seen {
            returned: false,
            carries: Fields::new(),
            ..inner.clone()
        };
        if inner.returned || !inner.carries.is_empty() {
            let follows = self.follower.follow(flow, Start::Made(at));
            seen.through(&inner.carries, &follows);
            if inner.returned {
                seen.add(&follows);
                seen.returned = follows.returned;
                seen.carries.extend(follows.carries);
            }
        }
        seen
    }
}
