use super::{INTERFACE, PRIVATE, PUBLIC_OR_PROTECTED, Planned, STATIC, User, View};
use crate::java::index::store::{Index, Module};
use crate::java::index::summary::{Kind, Reference, Role, Symbol};
use std::collections::{BTreeSet, HashMap, HashSet};

type Slots = HashMap<String, Vec<(Symbol, Symbol, bool)>>;

impl View<'_> {
    pub(super) fn above(&self, name: Symbol) -> Vec<Symbol> {
        walk(name, |name| {
            self.type_of(name).map_or(&[][..], |found| &found.supertypes)
        })
    }

    pub(super) fn below(&self, name: Symbol) -> Vec<Symbol> {
        walk(name, |name| self.subtypes.get(&name).map_or(&[][..], Vec::as_slice))
    }

    fn class_chain(&self, name: Symbol) -> Vec<Symbol> {
        let (mut chain, mut seen) = (vec![name], HashSet::from([name]));
        while let Some(found) = self.type_of(chain[chain.len() - 1]) {
            let parent = found.supertypes.first().copied().filter(|parent| {
                found.access & INTERFACE == 0
                    && self
                        .type_of(*parent)
                        .is_some_and(|parent| parent.access & INTERFACE == 0)
            });
            match parent.filter(|parent| seen.insert(*parent)) {
                Some(parent) => chain.push(parent),
                None => break,
            }
        }
        chain
    }

    fn member_of(&self, owner: Symbol, signature: &str) -> Option<Symbol> {
        let names = &self.index.names;
        let spelled = format!("{}#{signature}", names.text(owner));
        if let Some(element) = signature.strip_suffix("()") {
            let prefix = format!("{}#{element}()", names.text(owner));
            let members = self.type_of(owner)?.members.iter();
            return members
                .map(|member| member.name)
                .find(|name| names.text(*name).starts_with(&prefix));
        }
        let found = names.find(&spelled)?;
        (self.members.contains_key(&found) || self.bridges.contains_key(&found)).then_some(found)
    }

    fn declared(&self, target: Symbol) -> Symbol {
        let mut at = target;
        for _ in 0..16 {
            let Some((owner, signature)) = self.index.names.text(at).split_once('#') else {
                return at;
            };
            let Some(owner) = self.index.names.find(owner) else {
                return at;
            };
            let found = if signature.starts_with('<') {
                self.member_of(owner, signature)
            } else if signature.contains(':') {
                self.field_owners(owner)
                    .into_iter()
                    .find_map(|owner| self.member_of(owner, signature))
            } else {
                let chain = self.class_chain(owner).into_iter();
                chain
                    .chain(self.above(owner))
                    .find_map(|owner| self.member_of(owner, signature))
            };
            let Some(found) = found else { return at };
            match self.bridges.get(&found) {
                Some(next) if *next != at => at = *next,
                _ => return found,
            }
        }
        at
    }

    fn field_owners(&self, name: Symbol) -> Vec<Symbol> {
        let (mut order, mut seen, mut pending) = (Vec::new(), HashSet::new(), vec![name]);
        while let Some(at) = pending.pop() {
            if seen.insert(at) {
                order.push(at);
                pending.extend(
                    self.type_of(at)
                        .into_iter()
                        .flat_map(|found| found.supertypes.iter().copied()),
                );
            }
        }
        order
    }

    fn slots(&self, name: Symbol) -> Slots {
        let mut slots = Slots::new();
        let Some(found) = self.type_of(name) else { return slots };
        let names = &self.index.names;
        let mut put = |spelled: Symbol, method: Symbol| {
            let Some((_, signature)) = names.text(spelled).split_once('#') else {
                return;
            };
            let Some(end) = signature.find(')') else { return };
            let Some(member) = self.members.get(&method) else {
                return;
            };
            if !signature.starts_with('<') && member.access & (PRIVATE | STATIC) == 0 {
                let package_private = member.access & PUBLIC_OR_PROTECTED == 0;
                slots
                    .entry(signature[..=end].to_string())
                    .or_default()
                    .push((name, method, package_private));
            }
        };
        for member in &found.members {
            put(member.name, member.name);
        }
        for (bridge, _) in &found.bridges {
            put(*bridge, self.declared(*bridge));
        }
        slots
    }

    pub(super) fn relate_overrides(&mut self) {
        let mut cache: HashMap<Symbol, Slots> = HashMap::new();
        let mut pairs = Vec::new();
        for name in self.types.keys().copied() {
            let mut merged = Slots::new();
            for at in std::iter::once(name).chain(self.above(name)) {
                for (slot, found) in cache.entry(at).or_insert_with(|| self.slots(at)) {
                    merged.entry(slot.clone()).or_default().extend(found.iter().copied());
                }
            }
            let chain = self.class_chain(name);
            for declarations in merged.values() {
                pairs.extend(self.implemented(&chain, declarations));
            }
        }
        for (implementation, method) in pairs {
            self.overrides.entry(implementation).or_default().insert(method);
            self.overriders.entry(method).or_default().insert(implementation);
        }
    }

    /// The nearest declaration of a slot in a class and its superclasses, with each one it overrides.
    fn implemented(&self, chain: &[Symbol], declarations: &[(Symbol, Symbol, bool)]) -> Vec<(Symbol, Symbol)> {
        let nearest = chain
            .iter()
            .find_map(|at| declarations.iter().find(|(owner, ..)| owner == at));
        let Some((_, implementation, _)) = nearest else {
            return Vec::new();
        };
        let overridden = declarations.iter().filter(|(owner, method, package_private)| {
            method != implementation && (!package_private || self.same_package(*owner, *implementation))
        });
        overridden.map(|(_, method, _)| (*implementation, *method)).collect()
    }

    fn same_package(&self, owner: Symbol, method: Symbol) -> bool {
        let package = |symbol: Symbol| {
            let text = self.index.names.text(symbol);
            let name = text.split('#').next().unwrap_or(text);
            name.rsplit_once('/').map(|(package, _)| package.to_string())
        };
        package(owner) == package(method)
    }

    pub(super) fn resolve_users(&mut self) {
        let mut users: HashMap<Symbol, Vec<User>> = HashMap::new();
        let mut referring: HashMap<Symbol, HashSet<Symbol>> = HashMap::new();
        let mut resolved = HashMap::new();
        for module in self.index.modules.values() {
            let types = self.written_in(module);
            for Reference { target, from, kind } in &module.references {
                let owner = self.owner_of(*from);
                let Some((role, file)) = owner.and_then(|owner| types.get(&owner).copied()) else {
                    continue;
                };
                let target = *resolved.entry(*target).or_insert_with(|| self.declared(*target));
                if owner == Some(target) {
                    continue;
                }
                users.entry(target).or_default().push(User {
                    from: *from,
                    kind: *kind,
                    role,
                });
                if let Some(file) = file {
                    referring.entry(target).or_default().insert(file);
                }
            }
        }
        self.dispatch(&mut users);
        for found in users.values_mut() {
            found.sort_by_key(|user| (self.index.names.text(user.from), user.kind, user.role));
            found.dedup();
        }
        self.users = users;
        self.referring = referring;
    }

    /// The role and source file of each type of a module.
    fn written_in(&self, module: &Module) -> HashMap<Symbol, (Role, Option<Symbol>)> {
        let written = module.types.iter().map(|found| {
            let source = found.source.as_ref();
            let file = source.and_then(|path| self.index.names.find(&path.to_string_lossy()));
            (found.name, (found.role, file))
        });
        written.collect()
    }

    fn dispatch(&self, users: &mut HashMap<Symbol, Vec<User>>) {
        let dispatched: Vec<(Symbol, Vec<User>)> = self
            .overrides
            .iter()
            .map(|(implementation, methods)| {
                let calls = methods.iter().filter_map(|method| users.get(method)).flatten();
                (
                    *implementation,
                    calls.filter(|user| user.kind == Kind::Call).copied().collect(),
                )
            })
            .collect();
        for (implementation, calls) in dispatched {
            if !calls.is_empty() {
                users.entry(implementation).or_default().extend(calls);
            }
        }
    }
}

fn walk<'a>(from: Symbol, next: impl Fn(Symbol) -> &'a [Symbol]) -> Vec<Symbol> {
    let (mut found, mut seen, mut at) = (Vec::new(), HashSet::from([from]), 0);
    let mut current = from;
    loop {
        found.extend(next(current).iter().filter(|name| seen.insert(**name)));
        let Some(name) = found.get(at) else { return found };
        (current, at) = (*name, at + 1);
    }
}

pub(super) fn blind(index: &Index, plan: &[Planned]) -> HashMap<String, String> {
    let mut needs: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for module in plan {
        needs
            .entry(&module.id)
            .or_default()
            .extend(module.needs.iter().map(String::as_str));
    }
    for (id, module) in &index.modules {
        needs
            .entry(id)
            .or_default()
            .extend(module.needs.iter().map(String::as_str));
    }
    let listed: HashSet<&str> = plan.iter().map(|module| module.id.as_str()).collect();
    let mut blind: HashMap<String, String> = index
        .modules
        .keys()
        .filter(|id| !listed.contains(id.as_str()))
        .map(|id| (id.clone(), "the build's plan does not list the module".to_string()))
        .collect();
    let mut missing: Vec<&str> = needs.keys().copied().collect();
    missing.extend(needs.values().flatten().copied());
    missing.sort_unstable();
    missing.dedup();
    missing.retain(|id| index.modules.get(*id).is_none_or(|module| !module.problems.is_empty()));
    for id in missing {
        let why = match index.modules.get(id) {
            Some(_) => format!("module {id} is not whole"),
            None => format!("module {id} is not in the index"),
        };
        let (mut pending, mut seen) = (vec![id], HashSet::new());
        while let Some(at) = pending.pop() {
            if seen.insert(at) {
                blind.entry(at.to_string()).or_insert_with(|| why.clone());
                pending.extend(needs.get(at).into_iter().flatten());
            }
        }
    }
    blind
}
