//! The failures a call has by itself: a write of JPA, plain SQL, a remote call, a read that throws on an empty
//! result.
use super::super::facts::Facts;
use super::super::tx::managers::{Manager, qualifier};
use super::exceptions::{Exc, RUNTIME};
use super::rows::{Given, Rows};
use crate::java::bytecode::code::opcodes::{ARETURN, PUTFIELD};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::method::{MethodFlow, Sources as Value};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::is_abstract;
use crate::java::effects::kinds::summaries;
use crate::java::effects::kinds::table::REMOTE;
use crate::java::effects::races::repositories::Repositories;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

const DATA: &str = "org/springframework/dao/DataAccessException";
const EMPTY: &str = "org/springframework/dao/EmptyResultDataAccessException";
const JDBC: &[&str] = &[
    "org/springframework/jdbc/core/JdbcOperations",
    "org/springframework/jdbc/core/namedparam/NamedParameterJdbcOperations",
];
const CONTEXT: &[&str] = &[
    "Ljakarta/persistence/PersistenceContext;",
    "Ljavax/persistence/PersistenceContext;",
];
const MODIFYING: &str = "Lorg/springframework/data/jpa/repository/Modifying;";
const FLUSHES: &[&str] = &[
    "saveAndFlush",
    "saveAllAndFlush",
    "flush",
    "deleteAllInBatch",
    "deleteAllByIdInBatch",
    "deleteInBatch",
];
/// Methods that make an `EntityManager` or a session apart from the one of the transaction.
const OPENS: &[&str] = &["createEntityManager", "openSession"];
/// How far such an `EntityManager` is followed through helpers and fields.
const OPENED: usize = 3;
const SAVES: &[&str] = &["save", "saveAll"];

/// What a call raises, and the manager of the transaction it marks.
type Own = (Vec<Exc>, Manager);
type Known = HashMap<(usize, usize, Given), Rc<Option<Own>>>;

pub struct Sources<'a> {
    facts: Rc<Facts<'a>>,
    pub rows: Rows<'a>,
    known: RefCell<Known>,
}

fn marked(mut exc: Exc, label: String) -> Exc {
    exc.marked = Some(Rc::new(vec![label]));
    exc
}

impl<'a> Sources<'a> {
    pub fn new(facts: Rc<Facts<'a>>) -> Sources<'a> {
        Sources {
            rows: Rows::new(facts.program, facts.callers.clone()),
            facts,
            known: RefCell::default(),
        }
    }

    /// The failures of the call itself, or `None` when the call is to be followed into its method.
    pub fn direct(&self, flow: &Rc<MethodFlow>, at: usize, given: &Given) -> Rc<Option<Own>> {
        let key = (flow.id, at, given.clone());
        if let Some(known) = self.known.borrow().get(&key) {
            return known.clone();
        }
        let program = self.facts.program;
        let remote = || {
            let call = flow.call(at)?;
            let remote = program.kinds.direct(&call.owner, &call.name, &call.desc) == Some(REMOTE);
            remote.then(|| vec![Exc::from_library(RUNTIME, &call.owner)])
        };
        let plain = |found: Vec<Exc>| (found, Manager::Unknown);
        let found = (self.repository(flow, at, given))
            .or_else(|| self.entities(flow, at, given))
            .or_else(|| self.jdbc(flow, at).or_else(remote).map(plain));
        let found = Rc::new(found);
        self.known.borrow_mut().insert(key, found.clone());
        found
    }

    fn modifying(&self, repository: &str, name: &str, desc: &str) -> bool {
        let Some((owner, method)) = self.facts.program.declaration(repository, name, desc) else {
            return false;
        };
        owner.method(method).annotation(MODIFYING).is_some()
    }

    /// What a call on a JPA repository raises; `None` when the receiver is no such repository or the method has a
    /// body.
    fn repository(&self, flow: &Rc<MethodFlow>, at: usize, given: &Given) -> Option<Own> {
        let program = self.facts.program;
        let call = flow.call(at)?;
        let repositories = Repositories::new(program);
        let kind = repositories.receiver(flow, at)?;
        let body = program.declaration(&call.owner, &call.name, &call.desc);
        if body.is_some_and(|(owner, method)| !is_abstract(owner.method(method))) {
            return None;
        }
        let none = Some((Vec::new(), Manager::Unknown));
        let entity = repositories.entity(&kind);
        if !super::rows::jpa(program, &kind, entity.as_deref()) {
            return none;
        }
        let name = &*call.name;
        let now = FLUSHES.contains(&name)
            || self.modifying(&kind, name, &call.desc)
            || (SAVES.contains(&name) && self.rows.inserts_now(flow, at, entity.as_deref(), given));
        if !now {
            return none;
        }
        let proxy = self.facts.proxy(&kind, &call.name, &call.desc);
        let attribute = proxy.attribute();
        if attribute.is_some_and(|one| !one.propagation.joins()) {
            return none;
        }
        let manager = match attribute.filter(|one| !one.manager.is_empty()) {
            Some(one) => self.facts.managers.named(&one.manager),
            None => self.facts.managers.of_repository(&kind),
        };
        let exc = Exc {
            direct: false,
            ..Exc::from_library(DATA, DATA)
        };
        let kept = attribute.is_some_and(|one| !one.rolls_back(&program.index, DATA, true));
        let exc = if kept {
            exc
        } else {
            marked(exc, summaries::label(&call.owner, name, &call.desc))
        };
        Some((vec![exc], manager))
    }

    /// Whether the value is, or is made with, an `EntityManager` that the code opens itself and that so has a
    /// transaction of its own.
    fn opened(&self, flow: &MethodFlow, value: Option<Value<'_>>, depth: usize) -> bool {
        let program = self.facts.program;
        let identity = Origins::new(flow).identity(value);
        let made = |source: &u32| {
            let source = *source as usize;
            if flow.calls_one_of(source, OPENS) {
                return true;
            }
            if depth >= OPENED {
                return false;
            }
            if let Some(field) = flow.field(source) {
                return self.opened_field(field, depth);
            }
            let Some(call) = flow.call(source) else { return false };
            if let Some((owner, method)) = program.declaration(&call.owner, &call.name, &call.desc) {
                let body = program.flow(&owner, method);
                let mut returns = (0..body.len()).filter(|at| body.is(*at, ARETURN));
                return returns.any(|at| self.opened(&body, body.top(at), depth + 1));
            }
            self.opened(flow, flow.receiver(source), depth + 1)
        };
        if identity.terminals.items().iter().any(made) {
            return true;
        }
        let count = descriptor::argument_count(&flow.def().desc);
        let given = (0..count).filter(|position| identity.parameters.contains(flow.parameter_slot(*position)));
        let given: Vec<usize> = given.filter(|_| depth < OPENED).collect();
        let mut callers = self.rows.callers.of(flow).filter(|_| !given.is_empty());
        callers.any(|(caller, at)| {
            given
                .iter()
                .any(|position| self.opened(caller, caller.argument(*at, *position), depth + 1))
        })
    }

    /// Whether the class stores such an `EntityManager` in the field.
    fn opened_field(&self, field: &Member, depth: usize) -> bool {
        let program = self.facts.program;
        let Some(class) = program.index.node(&field.owner) else {
            return false;
        };
        (0..class.class.methods.len()).any(|method| {
            let body = program.flow(class, method);
            let stores =
                |at: &usize| body.is(*at, PUTFIELD) && body.field(*at).is_some_and(|stored| stored.name == field.name);
            (0..body.len())
                .filter(stores)
                .any(|at| self.opened(&body, body.operands(at).last().copied(), depth + 1))
        })
    }

    /// The manager behind an `EntityManager` or a query made with one.
    fn unit(&self, flow: &MethodFlow, at: usize) -> Manager {
        let mut value = flow.receiver(at);
        if self.opened(flow, value, 0) {
            return Manager::Unknown;
        }
        if self.facts.managers.single() {
            return Manager::Usual;
        }
        for _ in 0..12 {
            let identity = Origins::new(flow).identity(value);
            let [source] = identity.terminals.items() else { break };
            let source = *source as usize;
            if let Some(field) = flow.field(source) {
                let node = self.facts.program.index.node(&field.owner);
                let declared = node.and_then(|node| node.class.fields.iter().find(|one| one.name == field.name));
                let named = declared.is_none_or(|one| {
                    let context = one.any_annotation(CONTEXT);
                    let unit = annotations::strings(context, "unitName")
                        .iter()
                        .any(|name| !name.is_empty());
                    unit || qualifier(&one.visible_annotations).is_some()
                });
                return if named { Manager::Unknown } else { Manager::Usual };
            }
            value = flow.receiver(source);
        }
        Manager::Usual
    }

    /// What a call on an `EntityManager` or a JPA query raises.
    fn entities(&self, flow: &Rc<MethodFlow>, at: usize, given: &Given) -> Option<Own> {
        let program = self.facts.program;
        let call = flow.call(at)?;
        let owner: &Arc<str> = &call.owner;
        let space = if owner.starts_with("javax/") {
            "javax"
        } else {
            "jakarta"
        };
        let class = |kind: &str| format!("{space}/persistence/{kind}");
        let write = |now: bool| {
            let failure = || {
                marked(
                    Exc::from_library(&class("PersistenceException"), owner),
                    summaries::label(owner, &call.name, &call.desc),
                )
            };
            Some((now.then(failure).into_iter().collect(), self.unit(flow, at)))
        };
        if program.index.is_subtype(owner, &class("EntityManager")) {
            return match &*call.name {
                "persist" => write(self.rows.inserts_now(flow, at, None, given)),
                "flush" => write(true),
                _ => write(false),
            };
        }
        if program.index.is_subtype(owner, &class("Query")) {
            return match &*call.name {
                "executeUpdate" => write(true),
                "getSingleResult" => Some((vec![Exc::exactly(&class("NoResultException"))], Manager::Unknown)),
                _ => write(false),
            };
        }
        None
    }

    fn jdbc(&self, flow: &MethodFlow, at: usize) -> Option<Vec<Exc>> {
        let call = flow.call(at)?;
        if !self.facts.program.index.is_subtype_of_any(&call.owner, JDBC) {
            return None;
        }
        Some(match &*call.name {
            "queryForObject" | "queryForMap" => vec![Exc::exactly(EMPTY)],
            "update" | "batchUpdate" | "execute" => vec![Exc::from_library(DATA, DATA)],
            _ => Vec::new(),
        })
    }
}
