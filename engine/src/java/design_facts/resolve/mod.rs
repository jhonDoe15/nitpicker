//! `resolve/`: the types of the sources by name.
mod arity;
mod calls;
mod lookup;
mod references;
mod typer;

use super::ast::{Ast, Id, Kind, text};
use super::model::{FieldRef, Method, MethodRef, TypeInfo, Unit};
pub(super) use arity::Arity;
pub(super) use calls::{Resolved, on_self};
pub(super) use lookup::signature;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
pub(super) use typer::Ctx;

/// Where a name is looked up: the type it is written in, its file and the type variables in scope.
#[derive(Clone, Copy)]
pub(super) struct Site<'a> {
    pub owner: Option<usize>,
    pub unit: usize,
    pub type_vars: Option<&'a HashSet<String>>,
}

pub(super) struct Project<'t> {
    pub ast: Ast<'t>,
    pub units: Vec<Unit>,
    pub types: Vec<TypeInfo>,
    pub by_fqn: HashMap<String, Vec<usize>>,
    /// The calls already resolved, by the node of the call.
    pub calls: RefCell<HashMap<Id, Option<Resolved>>>,
    /// The methods that each constant table of a static final field names.
    pub tables: RefCell<HashMap<FieldRef, Vec<MethodRef>>>,
}

impl Project<'_> {
    pub(super) fn method(&self, method: MethodRef) -> &Method {
        &self.types[method.owner].methods[method.at]
    }

    pub(super) fn field_tree(&self, field: FieldRef) -> Id {
        self.types[field.owner].fields[field.at].node
    }

    pub(super) fn field_name(&self, field: FieldRef) -> &str {
        &self.types[field.owner].fields[field.at].name
    }

    /// The one type of the sources of that name.
    pub(super) fn find(&self, fqn: &str) -> Option<usize> {
        match self.by_fqn.get(fqn).map(Vec::as_slice) {
            Some([only]) => Some(*only),
            _ => None,
        }
    }

    fn known(&self, fqn: &str) -> bool {
        self.by_fqn.contains_key(fqn)
    }

    /// Resolves the `extends` and `implements` of a type once.
    pub(super) fn link(&self, index: usize) {
        let info = &self.types[index];
        if info.linked.replace(true) {
            return;
        }
        let class = self.ast.class(info.tree);
        let site = Site {
            owner: info.outer,
            unit: info.unit,
            type_vars: None,
        };
        let supers = class.extends.map(|tree| (tree, true));
        for (tree, superclass) in supers
            .into_iter()
            .chain(class.implements.iter().map(|tree| (*tree, false)))
        {
            if let Some(resolved) = self.resolve_tree(Some(tree), site) {
                info.supers.borrow_mut().push(resolved);
                if superclass {
                    info.superclass.set(Some(resolved));
                }
                continue;
            }
            let name = text::type_text(&self.ast, tree);
            let simple = name.rsplit('.').next().unwrap_or("");
            if !["Object", "Serializable", "Cloneable", "Record", "Enum"].contains(&simple) {
                info.leaves_sources.set(true);
            }
        }
    }

    pub(super) fn superclass(&self, index: usize) -> Option<usize> {
        self.link(index);
        self.types[index].superclass.get()
    }

    /// A member type of the type or of one of its supertypes, nearest first.
    fn member_type(&self, index: usize, name: &str) -> Option<usize> {
        let mut queue = VecDeque::from([index]);
        let mut seen = HashSet::new();
        while let Some(current) = queue.pop_front() {
            if !seen.insert(current) {
                continue;
            }
            if let Some(member) = self.types[current].nested.get(name) {
                return Some(*member);
            }
            self.link(current);
            queue.extend(self.types[current].supers.borrow().iter().copied());
        }
        None
    }

    /// The enclosing types and their members, then the imports of the file.
    pub(super) fn resolve_simple(&self, name: &str, site: Site) -> Option<usize> {
        if site.type_vars.is_some_and(|vars| vars.contains(name)) {
            return None;
        }
        let mut current = site.owner;
        while let Some(index) = current {
            let info = &self.types[index];
            if info.type_vars.contains(name) {
                return None;
            }
            let member = if info.simple == name {
                Some(index)
            } else {
                self.member_type(index, name)
            };
            if member.is_some() {
                return member;
            }
            current = info.outer;
        }
        self.imported(name, site.unit)
    }

    /// A single import, the package, then the one on-demand import that has the name.
    fn imported(&self, name: &str, unit: usize) -> Option<usize> {
        let unit = &self.units[unit];
        if let Some(single) = unit.single.get(name) {
            return self.find(single);
        }
        let same = if unit.pkg.is_empty() {
            name.to_string()
        } else {
            format!("{}.{name}", unit.pkg)
        };
        if self.known(&same) {
            return self.find(&same);
        }
        let found: HashSet<usize> = unit
            .on_demand
            .iter()
            .filter_map(|base| self.find(&format!("{base}.{name}")))
            .collect();
        if found.len() == 1 {
            found.into_iter().next()
        } else {
            None
        }
    }

    fn resolve_qualified(&self, names: &[String], site: Site) -> Option<usize> {
        let first = names.first()?;
        if let Some(first) = self.resolve_simple(first, site) {
            return self.walk(first, &names[1..]);
        }
        for end in 2..=names.len() {
            let fqn = names[..end].join(".");
            if self.known(&fqn) {
                return self.walk(self.find(&fqn)?, &names[end..]);
            }
        }
        None
    }

    fn walk(&self, start: usize, rest: &[String]) -> Option<usize> {
        rest.iter()
            .try_fold(start, |current, part| self.member_type(current, part))
    }

    /// The type of the sources that a written type names: a generic type is its raw type; an array, a primitive or a
    /// wildcard names none.
    pub(super) fn resolve_tree(&self, tree: Option<Id>, site: Site) -> Option<usize> {
        match self.ast.kind(tree?) {
            Kind::Identifier(name) => self.resolve_simple(name, site),
            Kind::Select(..) => self.resolve_qualified(&text::segments(&self.ast, tree?)?, site),
            Kind::Parameterized(inner, _) | Kind::Annotated(inner) => self.resolve_tree(Some(*inner), site),
            _ => None,
        }
    }
}
