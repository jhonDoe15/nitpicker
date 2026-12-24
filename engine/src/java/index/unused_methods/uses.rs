use super::framework::calls_by_reflection;
use crate::java::index::query::View;
use crate::java::index::summary::{Kind, Role, Symbol};
use std::collections::HashSet;

pub fn outermost(name: &str) -> &str {
    name.split(['#', '$']).next().unwrap_or(name)
}

pub fn handed_on(view: &View) -> HashSet<Symbol> {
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

pub fn modules_in_use<'a>(view: &View<'a>) -> HashSet<&'a str> {
    let mut found = HashSet::new();
    for (id, module) in &view.index.modules {
        let is_main = |from: Symbol| view.type_around(from).is_some_and(|user| user.role != Role::Test);
        for reference in &module.references {
            let used = view.module_of(reference.target).filter(|used| used != id && !found.contains(used));
            if let Some(used) = used.filter(|_| is_main(reference.from)) {
                found.insert(used);
            }
        }
    }
    found
}

pub struct Calls<'a>(HashSet<(&'a str, &'a str)>);

impl<'a> Calls<'a> {
    pub fn of(view: &'a View, wanted: HashSet<&str>) -> Calls<'a> {
        let names = &view.index.names;
        let mut found = HashSet::new();
        for reference in view.index.modules.values().flat_map(|module| &module.references) {
            let Some((owner, member)) = names.text(reference.target).split_once('#') else { continue };
            let name = member.split('(').next().unwrap_or(member);
            let from = outermost(names.text(reference.from));
            if wanted.contains(name) && outermost(owner) != from {
                found.insert((from, name));
            }
        }
        Calls(found)
    }

    pub fn to_another_type(&self, from: &str, method: &str) -> bool {
        self.0.contains(&(from, method))
    }
}
