//! `refused-member`: a member of an interface that several implementations only refuse.
use crate::project::design::facts::{Callable, Type, TypeKind};
use crate::project::design::index::{Index, listed};
use crate::project::rows::Row;
use rustc_hash::{FxHashMap, FxHashSet};

pub const RULE: &str = "refused-member";
const LEAST_REFUSALS: usize = 2;

/// The types that are no interface, by the id of each type above them.
type Below<'f> = FxHashMap<&'f str, Vec<&'f Type>>;

/// The ids above a type. A type that is its own supertype in a circle is among them.
fn above<'f>(item: &'f Type, index: &Index<'f>) -> FxHashSet<&'f str> {
    let mut found = FxHashSet::default();
    let mut pending: Vec<&str> = item.supertypes.iter().map(String::as_str).collect();
    while let Some(id) = pending.pop() {
        if found.insert(id) {
            let parents = index.find_type(id).map_or(&[][..], |parent| &parent.supertypes);
            pending.extend(parents.iter().map(String::as_str));
        }
    }
    found
}

fn parameter_types(callable: &Callable) -> String {
    let types: Vec<&str> = (callable.params.iter())
        .map(|param| param.kind.as_deref().unwrap_or_default())
        .collect();
    types.join(", ")
}

fn named<'i, 'f>(index: &'i Index<'f>, owner: &str, name: &'i str) -> impl Iterator<Item = &'f Callable> + use<'i, 'f> {
    let members = index.members(owner).iter().copied();
    members.filter(move |member| member.name == name)
}

/// Whether the member is the declared one: it takes the same types, or neither type has another one of its name.
fn answers(member: &Callable, declared: &Callable, index: &Index) -> bool {
    let is_only_one = |callable: &Callable| {
        (callable.owner.as_deref()).is_some_and(|owner| named(index, owner, &declared.name).count() == 1)
    };
    parameter_types(member) == parameter_types(declared)
        || (is_only_one(declared) && is_only_one(member) && member.params.len() <= declared.params.len())
}

/// The member of an implementation that refuses the declared one, unless a type below it answers.
fn refusing<'f>(declared: &Callable, implementation: &Type, below: &Below, index: &Index<'f>) -> Option<&'f Callable> {
    let name = &declared.name;
    let member =
        named(index, &implementation.id, name).find(|member| member.refuses && answers(member, declared, index))?;
    let mut lower = below.get(implementation.id.as_str()).into_iter().flatten();
    let is_overridden = lower.any(|item| named(index, &item.id, name).next().is_some());
    (index.is_production(&member.file) && !is_overridden).then_some(member)
}

fn row(contract: &Type, declared: &Callable, members: &[&Callable], index: &Index) -> Row {
    let sites: Vec<String> = members.iter().map(|member| index.site(member)).collect();
    let message = format!(
        "{} implementations of {name} only refuse `{member}`: {}. {name} is wider than what they can do; move \
         `{member}` to an interface that only the implementations able to answer it declare.",
        members.len(),
        listed(&sites),
        name = contract.name,
        member = declared.name,
    );
    let identity = format!("{}.{}({})", contract.id, declared.name, parameter_types(declared));
    Row::enforceable(RULE, &contract.file, identity, message).line(contract.line)
}

pub fn members(index: &Index) -> Vec<Row> {
    let mut below: Below = Below::default();
    let mut extended: FxHashSet<&str> = FxHashSet::default();
    for item in &index.types {
        if item.kind == TypeKind::Interface {
            extended.extend(above(item, index));
        } else {
            for id in above(item, index) {
                below.entry(id).or_default().push(item);
            }
        }
    }
    let mut rows = Vec::new();
    for contract in &index.types {
        let is_contract = contract.kind == TypeKind::Interface || extended.contains(contract.id.as_str());
        let Some(implementations) = below.get(contract.id.as_str()).filter(|_| is_contract) else {
            continue;
        };
        for declared in index.members(&contract.id) {
            let members: Vec<&Callable> = (implementations.iter())
                .filter_map(|implementation| refusing(declared, implementation, &below, index))
                .collect();
            if members.len() >= LEAST_REFUSALS {
                rows.push(row(contract, declared, &members, index));
            }
        }
    }
    rows
}
