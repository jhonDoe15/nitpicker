//! `pass-through-module`: a class or module that only forwards to another one, which other code uses directly.
use super::forwarding::{plain_forward, same_contract};
use crate::project::design::facts::{Callable, CallableKind, Type, TypeKind};
use crate::project::design::index::Index;
use crate::project::rows::Row;
use rustc_hash::FxHashSet;

pub const RULE: &str = "pass-through-module";
const LEAST_MEMBERS: usize = 3;
const REPOSITORY: [&str; 3] = ["repository", "repo", "dao"];
const WEB_EDGE: [&str; 3] = ["controller", "resource", "resolver"];

struct Hop<'f> {
    target: &'f Callable,
    receiver: Option<&'f str>,
}

fn ends_with(name: &str, endings: &[&str]) -> bool {
    let name = name.to_ascii_lowercase();
    endings.iter().any(|ending| name.ends_with(ending))
}

/// Whether the name of a type, or of a file without its ending, is one of a web edge.
fn is_web_edge(name: &str) -> bool {
    let is_word =
        |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    let stem = name.rsplit_once('.').filter(|(_, ending)| is_word(ending));
    ends_with(name, &WEB_EDGE) || stem.is_some_and(|(stem, _)| ends_with(stem, &WEB_EDGE))
}

fn is_wrapper_shape(item: &Type) -> bool {
    matches!(item.kind, TypeKind::Class | TypeKind::Module)
        && !item.adorned
        && !item.published
        && item.supertypes.is_empty()
        && item.fields.iter().all(|field| field.hidden)
}

fn hop<'f>(member: &'f Callable, index: &Index<'f>) -> Option<Hop<'f>> {
    let forward = plain_forward(member)?;
    let target = index.find_callable(&forward.target)?;
    let is_reached_alike = target.exported || (target.packaged && !member.exported);
    let returned = forward.returned || member.returns.as_deref() == Some("void");
    if !is_reached_alike || target.generics != member.generics || !same_contract(member, returned, target) {
        return None;
    }
    let call = member.calls.iter().find(|call| call.target == forward.target);
    Some(Hop {
        target,
        receiver: call.and_then(|call| call.receiver.as_deref()),
    })
}

/// The one type or module that all hops go to, when `item` holds it.
fn collaborator<'f>(item: &Type, hops: &[Hop], index: &Index<'f>) -> Option<&'f Type> {
    let first = hops.first()?;
    let is_one = |hop: &Hop| hop.target.owner == first.target.owner && hop.receiver == first.receiver;
    let found = index.owner(first.target)?;
    let is_held = match found.kind {
        TypeKind::Module => first.receiver.is_none(),
        _ => item.kind == TypeKind::Class && first.receiver.is_some_and(|receiver| receiver.starts_with("this.")),
    };
    (hops.iter().all(is_one) && is_held && found.file != item.file && index.is_production(&found.file)).then_some(found)
}

fn callers<'f>(of: &[&Callable], outside: &Type, index: &Index<'f>) -> Vec<&'f Callable> {
    let ids: FxHashSet<&str> = of.iter().map(|callable| callable.id.as_str()).collect();
    let uses = |caller: &Callable| {
        let targets = caller.calls.iter().map(|call| &call.target).chain(&caller.references);
        targets.into_iter().any(|target| ids.contains(target.as_str()))
    };
    (index.callables.iter().copied())
        .filter(|caller| caller.file != outside.file && uses(caller))
        .collect()
}

/// Whether the wrapper has a reason to stay: a module nothing uses may be found by its path, and a repository is kept
/// away from a web edge.
fn is_needed(item: &Type, members: &[&Callable], collaborator: &Type, index: &Index) -> bool {
    let callers = callers(members, item, index);
    if item.kind == TypeKind::Module {
        return callers.is_empty();
    }
    let name = |caller: &Callable| {
        index
            .owner(caller)
            .map_or(caller.file.clone(), |owner| owner.name.clone())
    };
    ends_with(&collaborator.name, &REPOSITORY) && callers.iter().any(|caller| is_web_edge(&name(caller)))
}

fn judged(item: &Type, index: &Index) -> Option<Row> {
    let members: Vec<&Callable> = (index.members(&item.id).iter().copied())
        .filter(|member| member.kind != CallableKind::Constructor)
        .collect();
    if members.len() < LEAST_MEMBERS || !members.iter().all(|member| member.exported || member.packaged) {
        return None;
    }
    let hops: Vec<Hop> = members.iter().map(|member| hop(member, index)).collect::<Option<_>>()?;
    let to = collaborator(item, &hops, index)?;
    let targets: Vec<&Callable> = hops.iter().map(|hop| hop.target).collect();
    let goes_around = callers(&targets, item, index)
        .iter()
        .any(|caller| caller.file != to.file);
    if !goes_around || is_needed(item, &members, to, index) {
        return None;
    }
    let kind = if members.iter().all(|member| member.exported) {
        "public functions"
    } else {
        "non-private methods"
    };
    let message = format!(
        "{name} only forwards: each of its {} {kind} passes its parameters unchanged to {to} ({}) and returns the \
         result, and other code already calls {to} directly. Use {to} where {name} is used, or give {name} something \
         to own (a policy, a type change, a narrower surface).",
        members.len(),
        to.file,
        name = item.name,
        to = to.name,
    );
    let row = Row::enforceable(RULE, &item.file, &item.id, message);
    Some(row.symbol(&item.name).line(item.line))
}

pub fn wrappers(index: &Index) -> Vec<Row> {
    let extended: FxHashSet<&str> = (index.types.iter())
        .flat_map(|item| &item.supertypes)
        .map(String::as_str)
        .collect();
    (index.types.iter())
        .filter(|item| is_wrapper_shape(item) && !extended.contains(item.id.as_str()))
        .filter_map(|item| judged(item, index))
        .collect()
}
