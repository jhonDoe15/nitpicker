use super::super::declared::Declared;
use super::{Subclasses, declares};
use crate::context::calls::Function;
use crate::java::types::project::JavaProject;
use std::collections::{HashMap, HashSet};

const JOINED: &str = "judged with the method it implements";

#[derive(Default)]
pub struct Families {
    list: Vec<Family>,
    generated: Vec<usize>,
}

const GENERATED: &str = "implemented by a generated method";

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
    let mut joining = Joining {
        project,
        list,
        members,
        union: Union((0..list.len()).collect()),
        below: HashSet::new(),
    };
    let mut generated = Vec::new();
    for (at, declared) in list.iter().enumerate().filter(|(_, declared)| declared.dynamic) {
        let subs = subclasses.get(&declared.class).map_or(&[][..], Vec::as_slice);
        let lineage = project.index.lineage(&declared.class);
        if subs
            .iter()
            .chain(lineage.iter())
            .any(|class| joining.unwritten(at, class))
        {
            generated.push(at);
        }
        joining.join(at, subs);
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for at in 0..list.len() {
        groups.entry(joining.union.root(at)).or_default().push(at);
    }
    let groups = groups.into_values().filter(|members| members.len() > 1);
    Families {
        list: groups.map(|members| joining.family(members)).collect(),
        generated,
    }
}

struct Joining<'a> {
    project: &'a JavaProject,
    list: &'a [Declared],
    members: &'a dyn Fn(&str, &str) -> Vec<usize>,
    union: Union,
    below: HashSet<usize>,
}

impl Joining<'_> {
    /// The methods of a class with the name and number of parameters of the method at `at`.
    fn shaped(&self, at: usize, class: &str) -> impl Iterator<Item = usize> {
        let list = self.list;
        let found = (self.members)(class, &list[at].method).into_iter();
        found.filter(move |other| list[*other].erased.len() == list[at].erased.len() && list[*other].dynamic)
    }

    fn overrides(&self, at: usize, other: usize) -> bool {
        let (one, other) = (&self.list[at], &self.list[other]);
        let mut positions = one.erased.iter().zip(&other.erased).enumerate();
        positions.all(|(at, (mine, theirs))| mine == theirs || one.generic[at] || other.generic[at])
    }

    fn own(&self, at: usize, class: &str) -> Vec<usize> {
        self.shaped(at, class)
            .filter(|other| self.overrides(at, *other))
            .collect()
    }

    fn unwritten(&self, at: usize, class: &str) -> bool {
        let declared = &self.list[at];
        let listed = self.project.sources.contains_key(class) && self.shaped(at, class).next().is_none();
        listed && declares(self.project, class, &declared.method, declared.erased.len())
    }

    /// Joins a method with the methods it overrides, and with those a subclass inherits beside it.
    fn join(&mut self, at: usize, subs: &[String]) {
        let class = &self.list[at].class;
        for ancestor in self
            .project
            .index
            .lineage(class)
            .iter()
            .filter(|ancestor| *ancestor != class)
        {
            for other in self.own(at, ancestor) {
                self.union.join(at, other);
                self.below.insert(at);
            }
        }
        for sub in subs {
            for mixed in self.project.index.lineage(sub).iter() {
                for other in self.own(at, mixed).into_iter().filter(|other| *other != at) {
                    self.union.join(at, other);
                }
            }
        }
    }

    fn family(&self, members: Vec<usize>) -> Family {
        let class = |at: usize| self.list[at].class.as_str();
        let top = || members.iter().copied().filter(|at| !self.below.contains(at));
        let interface = |at: &usize| self.project.index.get(class(*at)).is_some_and(|info| info.is_interface);
        let head = top().find(interface).or_else(|| top().next()).unwrap_or(members[0]);
        let classes: HashSet<&str> = members.iter().map(|at| class(*at)).collect();
        Family {
            head,
            overloaded: classes.len() < members.len(),
            members,
        }
    }
}

impl Families {
    pub fn join(&self, functions: &mut [Function]) {
        for at in &self.generated {
            functions[*at].incomplete.get_or_insert_with(|| GENERATED.to_string());
        }
        for family in &self.list {
            let reasons = family.members.iter().filter_map(|at| functions[*at].incomplete.clone());
            let reason = reasons
                .min()
                .or_else(|| family.overloaded.then(|| "overloaded and overridden".to_string()));
            let mut calls = Vec::new();
            for at in &family.members {
                calls.append(&mut functions[*at].calls);
                functions[*at].incomplete = Some(reason.clone().unwrap_or_else(|| JOINED.to_string()));
            }
            calls.sort_by(|one, other| (&one.file, one.line).cmp(&(&other.file, other.line)));
            let asynchronous = family.members.iter().any(|at| functions[*at].asynchronous);
            let head = &mut functions[family.head];
            if asynchronous {
                for call in &mut calls {
                    call.catch = None;
                }
            }
            head.asynchronous = asynchronous;
            head.calls = calls;
            head.incomplete = reason;
        }
    }
}
