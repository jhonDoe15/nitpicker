use super::framework::{called_by_name, harmless_on_method, harmless_on_type, is_management_interface, may_declare};
use super::signature::Signature;
use super::uses::outermost;
use crate::java::index::query::{Answer, User, View};
use crate::java::index::summary::{Member, Role, Symbol, Type};
use std::collections::{BTreeSet, HashSet};

const EVERY_PARENT: &str = "java/lang/Object";
const PRIVATE: u32 = 0x0002;
const STATIC: u32 = 0x0008;
const SYNTHETIC: u32 = 0x1000;
const ANNOTATION: u32 = 0x2000;

pub struct Candidate<'a> {
    pub owner: &'a Type,
    pub signature: Signature<'a>,
    pub callers: BTreeSet<Symbol>,
    pub called_from: Vec<Symbol>,
    pub tested_from: HashSet<&'a str>,
    pub is_private: bool,
    pub implementers: Vec<Symbol>,
}

fn family<'a>(view: &View<'a>, owner: &'a Type) -> Option<Vec<&'a Type>> {
    let Answer::Known(below) = view.subtypes(owner.name) else {
        return None;
    };
    let mut family = vec![owner];
    for name in below {
        family.push(view.type_of(name)?);
    }
    family.retain(|found| found.role != Role::Test);
    Some(family)
}

pub fn is_open_to_judgement(view: &View, owner: &Type, handed: &HashSet<Symbol>) -> bool {
    let names = &view.index.names;
    let plain = |found: &&Type| {
        found
            .annotations
            .iter()
            .all(|annotation| harmless_on_type(names.text(*annotation)))
            && !handed.contains(&found.name)
            && !view.named(found.name)
            && !is_management_interface(names.text(found.name))
    };
    owner.access & ANNOTATION == 0
        && (is_used(view, owner) || !owner.annotations.is_empty())
        && family(view, owner).is_some_and(|family| family.iter().all(plain))
}

fn is_used(view: &View, owner: &Type) -> bool {
    let names = &view.index.names;
    let own = outermost(names.text(owner.name));
    let Answer::Known(users) = view.users(owner.name) else {
        return true;
    };
    users
        .iter()
        .any(|user| user.role != Role::Test && outermost(names.text(user.from)) != own)
}

pub fn candidate<'a>(view: &View<'a>, owner: &'a Type, member: &'a Member) -> Option<Candidate<'a>> {
    let names = &view.index.names;
    let signature = Signature::read(names.text(member.name))?;
    let harmless = member
        .annotations
        .iter()
        .all(|annotation| harmless_on_method(names.text(*annotation)));
    let is_private = member.access & PRIVATE != 0;
    if member.access & SYNTHETIC != 0
        || !harmless
        || called_by_name(signature.name, signature.parameters.len(), |name| {
            has_field(view, owner, name)
        })
        || view.published(member.name) != Answer::Known(false)
        || view.named(member.name)
        || !view.overridden(member.name).is_empty()
        || (!is_private && member.access & STATIC == 0 && may_override(view, owner, signature.name))
    {
        return None;
    }
    let Answer::Known(mut methods) = view.overriders(member.name) else {
        return None;
    };
    if !methods.iter().all(|method| has_harmless_annotations(view, *method)) {
        return None;
    }
    let implementers = methods
        .iter()
        .filter_map(|method| Some(view.type_around(*method)?.name))
        .collect();
    methods.push(member.name);
    let (mut callers, mut tested_from) = (BTreeSet::new(), HashSet::new());
    for method in &methods {
        let Answer::Known(users) = view.direct_users(*method) else {
            return None;
        };
        let (tests, code): (Vec<&User>, Vec<&User>) = users.iter().partition(|user| user.role == Role::Test);
        callers.extend(code.iter().map(|user| user.from));
        tested_from.extend(tests.iter().filter_map(|user| view.module_of(user.from)));
    }
    let overrides_only_these = |method: &&Symbol| view.overridden(**method).iter().all(|above| methods.contains(above));
    let called_from = methods
        .iter()
        .filter(overrides_only_these)
        .filter_map(|method| only_named(view, *method))
        .collect();
    Some(Candidate {
        owner,
        signature,
        callers,
        called_from,
        tested_from,
        is_private,
        implementers,
    })
}

pub fn has_harmless_annotations(view: &View, method: Symbol) -> bool {
    let found = view
        .type_around(method)
        .and_then(|owner| owner.members.iter().find(|member| member.name == method));
    found.is_some_and(|member| {
        member
            .annotations
            .iter()
            .all(|kind| harmless_on_method(view.index.names.text(*kind)))
    })
}

/// The name a call from this method carries, when no other method of its type has it too.
fn only_named(view: &View, method: Symbol) -> Option<Symbol> {
    let names = &view.index.names;
    let name = name_of(names.text(method));
    let alike = view
        .type_around(method)?
        .members
        .iter()
        .filter(|other| name_of(names.text(other.name)) == name);
    names.find(name).filter(|_| alike.count() == 1)
}

fn name_of(member: &str) -> &str {
    member.split('(').next().unwrap_or(member)
}

fn has_field(view: &View, owner: &Type, field: &str) -> bool {
    owner.members.iter().any(|member| {
        let declared = view.index.names.text(member.name).split_once('#');
        declared
            .and_then(|(_, member)| member.split_once(':'))
            .is_some_and(|(name, _)| name == field)
    })
}

pub fn may_override(view: &View, owner: &Type, method: &str) -> bool {
    let Some(family) = family(view, owner) else { return true };
    may_declare(EVERY_PARENT, method)
        || family.iter().any(|found| {
            let above = view.ancestors(found.name);
            let outside = above.iter().filter(|parent| view.type_of(**parent).is_none());
            outside
                .into_iter()
                .any(|parent| may_declare(view.index.names.text(*parent), method))
        })
}
