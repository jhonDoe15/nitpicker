//! The failures a call has by itself: a write of JPA, plain SQL, a remote call, a read that throws on an empty
//! result.
use super::super::handlers::{Exc, RUNTIME};
use super::super::tx::attributes;
use super::rows;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{Program, is_abstract};
use crate::java::effects::kinds::summaries;
use crate::java::effects::kinds::table::REMOTE;
use crate::java::effects::races::repositories::Repositories;
use std::rc::Rc;

const DATA: &str = "org/springframework/dao/DataAccessException";
const EMPTY: &str = "org/springframework/dao/EmptyResultDataAccessException";
const JDBC: &[&str] = &[
    "org/springframework/jdbc/core/JdbcOperations",
    "org/springframework/jdbc/core/namedparam/NamedParameterJdbcOperations",
];
const MODIFYING: &str = "Lorg/springframework/data/jpa/repository/Modifying;";
const FLUSHES: &[&str] =
    &["saveAndFlush", "saveAllAndFlush", "flush", "deleteAllInBatch", "deleteAllByIdInBatch", "deleteInBatch"];
const SAVES: &[&str] = &["save", "saveAll"];

fn marked(mut exc: Exc, label: String) -> Exc {
    exc.marked = Some(Rc::new(vec![label]));
    exc
}

fn modifying(program: &Program, repository: &str, name: &str, desc: &str) -> bool {
    let Some((owner, method)) = program.declaration(repository, name, desc) else { return false };
    let method = owner.method(method);
    method.visible_annotations.iter().chain(&method.invisible_annotations).any(|one| &*one.desc == MODIFYING)
}

/// What a call on a JPA repository raises; `None` when the receiver is no such repository or the method has a body.
fn repository(program: &Program, flow: &MethodFlow, at: usize) -> Option<Vec<Exc>> {
    let call = flow.call(at)?;
    let repositories = Repositories::new(program);
    let kind = repositories.receiver(flow, at)?;
    let body = program.declaration(&call.owner, &call.name, &call.desc);
    if body.is_some_and(|(owner, method)| !is_abstract(owner.method(method))) {
        return None;
    }
    let entity = repositories.entity(&kind);
    if !rows::jpa(program, &kind, entity.as_deref()) {
        return Some(Vec::new());
    }
    let name = &*call.name;
    let now = FLUSHES.contains(&name)
        || modifying(program, &kind, name, &call.desc)
        || (SAVES.contains(&name) && rows::inserts_now(program, flow, at, entity.as_deref()));
    let attribute = attributes::attribute(program, &kind, name, &call.desc);
    if !now || attribute.as_ref().is_some_and(|one| !one.propagation.joins()) {
        return Some(Vec::new());
    }
    let exc = Exc::new(DATA, true);
    let kept = attribute.is_some_and(|one| !one.rolls_back(&program.index, DATA, true));
    Some(vec![if kept { exc } else { marked(exc, summaries::label(&call.owner, name, &call.desc)) }])
}

/// What a call on an `EntityManager` or a JPA query raises.
fn manager(program: &Program, flow: &MethodFlow, at: usize) -> Option<Vec<Exc>> {
    let call = flow.call(at)?;
    let owner = &*call.owner;
    let space = if owner.starts_with("javax/") { "javax" } else { "jakarta" };
    let is = |kind: &str| program.index.is_subtype(owner, &format!("{space}/persistence/{kind}"));
    let failure = |kind: &str, open: bool| Exc::new(&format!("{space}/persistence/{kind}"), open);
    let label = || summaries::label(owner, &call.name, &call.desc);
    let write = |now: bool| {
        let exc = failure("PersistenceException", true);
        Some(now.then(|| marked(exc, label())).into_iter().collect())
    };
    if is("EntityManager") {
        return match &*call.name {
            "persist" => write(rows::inserts_now(program, flow, at, None)),
            "flush" => write(true),
            _ => Some(Vec::new()),
        };
    }
    if is("Query") {
        return match &*call.name {
            "executeUpdate" => write(true),
            "getSingleResult" => Some(vec![failure("NoResultException", false)]),
            _ => Some(Vec::new()),
        };
    }
    None
}

fn jdbc(program: &Program, flow: &MethodFlow, at: usize) -> Option<Vec<Exc>> {
    let call = flow.call(at)?;
    if !program.index.is_subtype_of_any(&call.owner, JDBC) {
        return None;
    }
    Some(match &*call.name {
        "queryForObject" | "queryForMap" => vec![Exc::new(EMPTY, false)],
        "update" | "batchUpdate" | "execute" => vec![Exc::new(DATA, true)],
        _ => Vec::new(),
    })
}

/// The failures of the call itself, or `None` when the call is to be followed into its method.
pub fn direct(program: &Program, flow: &MethodFlow, at: usize) -> Option<Vec<Exc>> {
    let call = flow.call(at)?;
    let known =
        repository(program, flow, at).or_else(|| manager(program, flow, at)).or_else(|| jdbc(program, flow, at));
    known.or_else(|| {
        let remote = program.kinds.direct(&call.owner, &call.name, &call.desc) == Some(REMOTE);
        remote.then(|| vec![Exc::new(RUNTIME, true)])
    })
}
