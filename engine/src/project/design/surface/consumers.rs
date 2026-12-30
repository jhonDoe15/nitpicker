//! `disjoint-consumer-groups`: a class whose callers fall into groups that share nothing.
use crate::project::by_code_units;
use crate::project::design::facts::{Callable, CallableKind, Type, TypeKind};
use crate::project::design::index::{Index, listed_to, quoted};
use crate::project::rows::Row;
use rustc_hash::{FxHashMap, FxHashSet};
use std::hash::Hash;

pub const RULE: &str = "disjoint-consumer-groups";
const LEAST_USED: usize = 4;
const LEAST_MEMBERS: usize = 2;
const LEAST_GROUPS: usize = 2;
const LISTED_FILES: usize = 3;

/// The files that use each callable.
type Users<'f> = FxHashMap<&'f str, FxHashSet<&'f str>>;

#[derive(PartialEq, Eq, Hash)]
enum Resource<'f> {
    Helper(&'f str),
    Field(&'f str),
}

/// A member that other files use, with what it touches of its class.
struct Used<'f> {
    member: &'f Callable,
    files: FxHashSet<&'f str>,
    resources: FxHashSet<Resource<'f>>,
}

fn targets(callable: &Callable) -> impl Iterator<Item = &String> {
    let called = callable.calls.iter().map(|call| &call.target);
    called.chain(&callable.references)
}

fn users<'f>(index: &Index<'f>) -> Users<'f> {
    let mut users = Users::default();
    for callable in &index.callables {
        for target in targets(callable) {
            users.entry(target).or_default().insert(&callable.file);
        }
    }
    for item in &index.types {
        for target in &item.references {
            users.entry(target).or_default().insert(&item.file);
        }
    }
    users
}

/// The helpers and fields of its class that a member reaches.
fn resources<'f>(member: &'f Callable, index: &Index<'f>) -> FxHashSet<Resource<'f>> {
    let mut found = FxHashSet::from_iter([Resource::Helper(&member.id)]);
    let mut pending = vec![member];
    while let Some(current) = pending.pop() {
        found.extend(current.own_fields.iter().map(|field| Resource::Field(field)));
        let helpers = targets(current).filter_map(|target| index.find_callable(target));
        for helper in helpers.filter(|helper| helper.owner == member.owner) {
            if found.insert(Resource::Helper(&helper.id)) {
                pending.push(helper);
            }
        }
    }
    found
}

fn shares<T: Eq + Hash>(left: &FxHashSet<T>, right: &FxHashSet<T>) -> bool {
    left.iter().any(|item| right.contains(item))
}

/// The members that are linked by a file that uses them or by what they touch.
fn linked(mut rest: Vec<Used>) -> Vec<Vec<Used>> {
    let mut groups = Vec::new();
    while !rest.is_empty() {
        let mut group = vec![rest.remove(0)];
        let mut next = 0;
        while next < group.len() {
            let current = &group[next];
            let is_linked =
                |other: &Used| shares(&current.files, &other.files) || shares(&current.resources, &other.resources);
            let (joined, apart): (Vec<Used>, Vec<Used>) = rest.into_iter().partition(is_linked);
            group.extend(joined);
            rest = apart;
            next += 1;
        }
        groups.push(group);
    }
    groups
}

/// Whether a group has state of its own and calls other code of the project.
fn is_work(group: &[Used]) -> bool {
    let holds_state = (group.iter())
        .flat_map(|used| &used.resources)
        .any(|resource| matches!(resource, Resource::Field(_)));
    let working = group.iter().filter(|used| !used.member.calls.is_empty()).count();
    holds_state && working >= LEAST_MEMBERS
}

fn described(group: &[Used]) -> String {
    let mut names: Vec<&str> = group.iter().map(|used| used.member.name.as_str()).collect();
    names.sort_by(|left, right| by_code_units(left, right));
    let files: FxHashSet<&str> = group.iter().flat_map(|used| used.files.iter().copied()).collect();
    let mut files: Vec<&str> = files.into_iter().collect();
    files.sort_by(|left, right| by_code_units(left, right));
    format!("{} (used by {})", quoted(&names), listed_to(LISTED_FILES, &files))
}

fn judged<'f>(owner: &'f Type, users: &Users<'f>, index: &Index<'f>) -> Option<Row> {
    let members = (index.members(&owner.id).iter().copied())
        .filter(|member| member.exported && !member.entry && member.kind != CallableKind::Constructor);
    let used: Vec<Used> = members
        .filter_map(|member| {
            let mut files = users.get(member.id.as_str())?.clone();
            files.remove(owner.file.as_str());
            (!files.is_empty()).then(|| Used {
                member,
                files,
                resources: resources(member, index),
            })
        })
        .collect();
    if used.len() < LEAST_USED {
        return None;
    }
    let mut groups: Vec<String> = (linked(used).iter())
        .filter(|group| group.len() >= LEAST_MEMBERS && is_work(group))
        .map(|group| described(group))
        .collect();
    if groups.len() < LEAST_GROUPS {
        return None;
    }
    groups.sort_by(|left, right| by_code_units(left, right));
    let message = format!(
        "{name} serves {} separate groups of callers that each use fields of their own: {}. Each caller still depends \
         on all of {name}; give each group its own smaller module or interface.",
        groups.len(),
        groups.join("; "),
        name = owner.name,
    );
    let row = Row::enforceable(RULE, &owner.file, &owner.id, message);
    Some(row.symbol(&owner.name).line(owner.line))
}

pub fn groups(index: &Index) -> Vec<Row> {
    let users = users(index);
    (index.types.iter().copied())
        .filter(|owner| owner.kind == TypeKind::Class && owner.exported && !owner.published)
        .filter_map(|owner| judged(owner, &users, index))
        .collect()
}
