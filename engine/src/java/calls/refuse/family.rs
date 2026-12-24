use super::super::declared::Declared;
use super::Subclasses;
use crate::context::calls::Function;
use crate::java::types::project::JavaProject;
use std::collections::{HashMap, HashSet};

const JOINED: &str = "judged with the method it implements";

#[derive(Default)]
pub struct Families {
    list: Vec<Family>,
}

struct Family {
    head: usize,
    members: Vec<usize>,
    overloaded: bool,
}

struct Union(Vec<usize>);

impl Union {
    fn root(&mut self, mut at: usize) -> usize {
        while self.0[at] != at {
            self.0[at] = self.0[self.0[at]];
            at = self.0[at];
        }
        at
    }

    fn join(&mut self, one: usize, other: usize) {
        let (one, other) = (self.root(one), self.root(other));
        self.0[one.max(other)] = one.min(other);
    }
}

pub fn families(
    project: &JavaProject,
    subclasses: &Subclasses,
    list: &[Declared],
    members: &dyn Fn(&str, &str) -> Vec<usize>,
) -> Families {
    let mut union = Union((0..list.len()).collect());
    let mut below = HashSet::new();
    let own = |at: usize, class: &str| {
        let found = members(class, &list[at].method).into_iter();
        let same = found.filter(|other| list[*other].erased.len() == list[at].erased.len() && list[*other].dynamic);
        same.collect::<Vec<_>>()
    };
    for (at, declared) in list.iter().enumerate().filter(|(_, declared)| declared.dynamic) {
        let lineage = project.index.lineage(&declared.class);
        for ancestor in lineage.iter().filter(|ancestor| **ancestor != declared.class) {
            for other in own(at, ancestor) {
                union.join(at, other);
                below.insert(at);
            }
        }
        for sub in subclasses.get(&declared.class).into_iter().flatten() {
            for mixed in project.index.lineage(sub).iter() {
                for other in own(at, mixed).into_iter().filter(|other| *other != at) {
                    union.join(at, other);
                }
            }
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for at in 0..list.len() {
        groups.entry(union.root(at)).or_default().push(at);
    }
    let family = |members: Vec<usize>| {
        let top = || members.iter().copied().filter(|at| !below.contains(at));
        let interface = |at: &usize| project.index.get(&list[*at].class).is_some_and(|info| info.is_interface);
        let head = top().find(interface).or_else(|| top().next()).unwrap_or(members[0]);
        let classes: HashSet<&str> = members.iter().map(|at| list[*at].class.as_str()).collect();
        let overloaded = classes.len() < members.len();
        Family { head, members, overloaded }
    };
    Families { list: groups.into_values().filter(|members| members.len() > 1).map(family).collect() }
}

impl Families {
    pub fn join(&self, functions: &mut [Function]) {
        for family in &self.list {
            let reasons = family.members.iter().filter_map(|at| functions[*at].incomplete.clone());
            let reason = reasons.min().or_else(|| family.overloaded.then(|| "overloaded and overridden".to_string()));
            let mut calls = Vec::new();
            for at in &family.members {
                calls.append(&mut functions[*at].calls);
                functions[*at].incomplete = Some(reason.clone().unwrap_or_else(|| JOINED.to_string()));
            }
            calls.sort_by(|one, other| (&one.file, one.line).cmp(&(&other.file, other.line)));
            let asynchronous = family.members.iter().any(|at| functions[*at].asynchronous);
            let head = &mut functions[family.head];
            if asynchronous {
                calls.iter_mut().for_each(|call| call.catch = None);
            }
            head.asynchronous = asynchronous;
            head.calls = calls;
            head.incomplete = reason;
        }
    }
}
