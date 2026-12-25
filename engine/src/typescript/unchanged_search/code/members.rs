//! What a module does with the members of its classes, looked up by name. It is worked out once for each module.
use super::{Function, Id, Kind, Module, Role};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub struct Members {
    /// Members of `this` that get another value.
    replaced: HashSet<String>,
    /// Members of any object that get something else than a new, empty list, map or object.
    refilled: HashSet<String>,
    /// Members of `this` whose list, map or object also gets another name.
    shared: HashSet<String>,
    /// The classes that declare a method or accessor.
    declared: HashMap<String, Vec<usize>>,
}

impl Module {
    fn members(&self) -> &Members {
        self.members.get_or_init(|| {
            let mut found = Members::default();
            let mut used = HashSet::new();
            for node in &self.nodes {
                match node.kind {
                    Kind::Assign { target, value, .. } => {
                        let Kind::Member { object, name } = self.kind(target) else {
                            continue;
                        };
                        if matches!(self.kind(*object), Kind::This) {
                            found.replaced.insert(name.clone());
                        }
                        if !self.is_new(value) {
                            found.refilled.insert(name.clone());
                        }
                    }
                    Kind::Member { ref name, .. } => drop(used.insert(name.as_str())),
                    _ => {}
                }
            }
            for (id, node) in self.nodes.iter().enumerate() {
                if let Kind::Member { object, name } = &node.kind
                    && matches!(self.kind(*object), Kind::This)
                    && self.gets_another_name(id, &used)
                {
                    found.shared.insert(name.clone());
                }
            }
            for (index, class) in self.classes.iter().enumerate() {
                for (name, _) in class.methods.iter().chain(&class.accessors) {
                    found.declared.entry(name.clone()).or_default().push(index);
                }
            }
            found
        })
    }

    /// An empty list or object, or a new object that is given nothing.
    pub fn is_new(&self, value: Id) -> bool {
        match self.kind(value) {
            Kind::Array(items) => items.is_empty(),
            Kind::Object(entries) => entries.is_empty(),
            Kind::Call { given, makes, .. } => *makes && given.is_empty(),
            _ => false,
        }
    }

    /// Whether the value of a member goes to a place where it is no longer known as that member. A method that gives it
    /// back counts when this module calls it.
    fn gets_another_name(&self, member: Id, used: &HashSet<&str>) -> bool {
        let mut at = member;
        loop {
            let above = self.parent(at);
            let given_back = |holder: Option<usize>| {
                let function = holder.map(|holder| self.function(holder));
                let name = function
                    .filter(|function| function.class.is_some())
                    .and_then(|one| one.name.as_deref());
                name.is_none_or(|name| used.contains(name))
            };
            return match self.kind(above) {
                Kind::Logic { .. } | Kind::Sequence(_) | Kind::Await(_) if above != at => {
                    at = above;
                    continue;
                }
                Kind::Choice { test, .. } if *test != at => {
                    at = above;
                    continue;
                }
                Kind::Assign { value, .. } => *value == at,
                Kind::Call { callee, given, .. } => {
                    *callee != at && !given.iter().any(|item| item.value == at && item.spread)
                }
                Kind::Array(items) => !items.iter().any(|item| item.value == at && item.spread),
                Kind::Object(_) | Kind::Declare { .. } | Kind::Yield(_) => true,
                Kind::Return(_) => given_back(self.holder(above)),
                Kind::Function(function) if self.function(*function).body == at => given_back(Some(*function)),
                _ => false,
            };
        }
    }

    pub fn replaces(&self, name: &str) -> bool {
        self.members().replaced.contains(name)
    }

    /// Whether a member only ever holds new objects that have no other name.
    pub fn keeps_own(&self, name: &str) -> bool {
        !self.members().refilled.contains(name) && !self.members().shared.contains(name)
    }

    /// Whether a class of the module that extends this one declares the method again.
    pub fn overrides(&self, class: usize, name: &str) -> bool {
        let declared = self.members().declared.get(name);
        declared
            .into_iter()
            .flatten()
            .any(|other| *other != class && self.descends(*other, class))
    }

    fn descends(&self, class: usize, from: usize) -> bool {
        let mut at = class;
        for _ in 0..self.classes.len() {
            let base = self.classes[at].base.map(|base| &self.symbols[base].role);
            match base {
                Some(Role::Class(base)) if *base == from => return true,
                Some(Role::Class(base)) => at = *base,
                _ => return false,
            }
        }
        false
    }
}

impl Function {
    /// Whether a call hands back a promise or an iterator instead of what the body returns.
    pub fn is_suspended(&self) -> bool {
        self.waits || self.yields
    }
}
