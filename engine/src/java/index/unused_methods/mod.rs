use super::query::{Answer, View};
use super::summary::{Kind, Member, Role, Symbol, Type};
use framework::{called_by_name, calls_by_reflection, harmless_on_method, harmless_on_type, is_management_interface, may_declare};
use serde_json::{Value, json};
use signature::Signature;
use std::collections::{HashMap, HashSet};
use std::path::Path;

mod framework;
mod place;
mod signature;

const RULE: &str = "coupling/unused-method";
const EVERY_PARENT: &str = "java/lang/Object";
const PRIVATE: u32 = 0x0002;
const STATIC: u32 = 0x0008;
const SYNTHETIC: u32 = 0x1000;
const ANNOTATION: u32 = 0x2000;

struct Candidate<'a> {
    owner: &'a Type,
    signature: Signature<'a>,
    tested: bool,
}

pub fn unused_methods(view: &View) -> Vec<Value> {
    if !view.whole() {
        return Vec::new();
    }
    let handed = handed_on(view);
    let mut files: HashMap<&Path, Vec<Candidate>> = HashMap::new();
    for module in view.index.modules.values() {
        for owner in module.types.iter().filter(|owner| owner.role == Role::Main) {
            let Some(source) = owner.source.as_deref() else { continue };
            if !is_open_to_judgement(view, owner, &handed) {
                continue;
            }
            let unused = owner.members.iter().filter_map(|member| candidate(view, owner, member));
            files.entry(source).or_default().extend(unused);
        }
    }
    let mut rows: Vec<Value> = files
        .into_iter()
        .filter(|(_, candidates)| !candidates.is_empty())
        .flat_map(|(source, candidates)| rows(view, source, &candidates))
        .collect();
    rows.sort_by_cached_key(Value::to_string);
    rows
}

fn rows(view: &View, source: &Path, candidates: &[Candidate]) -> Vec<Value> {
    let Some(places) = place::Places::read(source) else { return Vec::new() };
    let row = |candidate: &Candidate| {
        let owner = view.index.names.text(candidate.owner.name);
        let line = places.line(owner, &candidate.signature)?;
        let callers = if candidate.tested { "only tests call it" } else { "nothing in the build calls it" };
        Some(json!({
            "rule": RULE,
            "source": source,
            "line": line,
            "symbol": format!("{}#{}", owner.replace('/', "."), candidate.signature.shown()),
            "values": { "callers": callers },
        }))
    };
    candidates.iter().filter_map(row).collect()
}

fn outermost(name: &str) -> &str {
    name.split(['#', '$']).next().unwrap_or(name)
}

fn handed_on(view: &View) -> HashSet<Symbol> {
    let names = &view.index.names;
    let owner = |from: Symbol| outermost(names.text(from));
    let references = || view.index.modules.values().flat_map(|module| &module.references);
    let bridged: HashSet<&str> = references()
        .filter(|reference| calls_by_reflection(names.text(reference.target)))
        .map(|reference| owner(reference.from))
        .collect();
    let mut found: HashSet<Symbol> = bridged.iter().filter_map(|name| names.find(name)).collect();
    for reference in references() {
        let from = owner(reference.from);
        let is_literal = reference.kind == Kind::Literal && from != outermost(names.text(reference.target));
        if is_literal || bridged.contains(from) {
            found.insert(reference.target);
        }
    }
    found
}

fn family<'a>(view: &View<'a>, owner: &'a Type) -> Option<Vec<&'a Type>> {
    let Answer::Known(below) = view.subtypes(owner.name) else { return None };
    let mut family = vec![owner];
    for name in below {
        family.push(view.type_of(name)?);
    }
    family.retain(|found| found.role != Role::Test);
    Some(family)
}

fn is_open_to_judgement(view: &View, owner: &Type, handed: &HashSet<Symbol>) -> bool {
    let names = &view.index.names;
    let plain = |found: &&Type| {
        found.annotations.iter().all(|annotation| harmless_on_type(names.text(*annotation)))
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
    let Answer::Known(users) = view.users(owner.name) else { return true };
    users.iter().any(|user| user.role != Role::Test && outermost(names.text(user.from)) != own)
}

fn candidate<'a>(view: &View<'a>, owner: &'a Type, member: &'a Member) -> Option<Candidate<'a>> {
    let names = &view.index.names;
    let signature = Signature::read(names.text(member.name))?;
    let harmless = member.annotations.iter().all(|annotation| harmless_on_method(names.text(*annotation)));
    if member.access & (PRIVATE | SYNTHETIC) != 0
        || !harmless
        || called_by_name(signature.name, signature.parameters.len(), |name| has_field(view, owner, name))
        || view.published(member.name) != Answer::Known(false)
        || view.named(member.name)
        || !view.overridden(member.name).is_empty()
        || (member.access & STATIC == 0 && may_override(view, owner, signature.name))
    {
        return None;
    }
    let Answer::Known(mut methods) = view.overriders(member.name) else { return None };
    methods.push(member.name);
    let mut tested = false;
    for method in methods {
        let Answer::Known(users) = view.direct_users(method) else { return None };
        if users.iter().any(|user| user.role != Role::Test) {
            return None;
        }
        tested |= !users.is_empty();
    }
    Some(Candidate { owner, signature, tested })
}

fn has_field(view: &View, owner: &Type, field: &str) -> bool {
    owner.members.iter().any(|member| {
        let declared = view.index.names.text(member.name).split_once('#').and_then(|(_, member)| member.split_once(':'));
        declared.is_some_and(|(name, _)| name == field)
    })
}

fn may_override(view: &View, owner: &Type, method: &str) -> bool {
    let Some(family) = family(view, owner) else { return true };
    may_declare(EVERY_PARENT, method) || family.iter().any(|found| {
        let above = view.ancestors(found.name);
        let outside = above.iter().filter(|parent| view.type_of(**parent).is_none());
        outside.into_iter().any(|parent| may_declare(view.index.names.text(*parent), method))
    })
}
