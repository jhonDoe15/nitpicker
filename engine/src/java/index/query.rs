use super::store::{Index, Module};
use super::summary::{Kind, Member, Reference, Role, Symbol, Type};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap, HashSet};

const PUBLIC_OR_PROTECTED: u32 = 0x0001 | 0x0004;
const PRIVATE: u32 = 0x0002;
const STATIC: u32 = 0x0008;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer<T> {
    Known(T),
    Unknown(String),
}

#[derive(Debug, Default, Deserialize)]
pub struct Planned {
    pub id: String,
    #[serde(default)]
    pub needs: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct User {
    pub from: Symbol,
    pub kind: Kind,
    pub role: Role,
}

pub struct View<'a> {
    pub index: &'a Index,
    types: HashMap<Symbol, Option<(&'a str, &'a Type)>>,
    members: HashMap<Symbol, &'a Member>,
    users: HashMap<Symbol, Vec<User>>,
    subtypes: HashMap<Symbol, Vec<Symbol>>,
    blind: HashMap<String, String>,
}

impl<'a> View<'a> {
    pub fn new(index: &'a Index, plan: &[Planned]) -> View<'a> {
        let mut types = HashMap::new();
        let mut members = HashMap::new();
        let mut subtypes: HashMap<Symbol, Vec<Symbol>> = HashMap::new();
        for (id, module) in &index.modules {
            for found in &module.types {
                types.entry(found.name).and_modify(|known| *known = None).or_insert(Some((id.as_str(), found)));
                members.extend(found.members.iter().map(|member| (member.name, member)));
                for supertype in &found.supertypes {
                    subtypes.entry(*supertype).or_default().push(found.name);
                }
            }
        }
        for found in subtypes.values_mut() {
            found.sort_by_key(|name| index.names.text(*name));
            found.dedup();
        }
        let blind = blind(index, plan);
        let mut view = View { index, types, members, users: HashMap::new(), subtypes, blind };
        view.users = view.resolve_users();
        view
    }

    fn resolve_users(&self) -> HashMap<Symbol, Vec<User>> {
        let mut users: HashMap<Symbol, Vec<User>> = HashMap::new();
        let mut resolved = HashMap::new();
        for module in self.index.modules.values() {
            let roles: HashMap<Symbol, Role> = module.types.iter().map(|found| (found.name, found.role)).collect();
            for Reference { target, from, kind } in &module.references {
                let text = self.index.names.text(*from);
                let owner = self.index.names.find(text.split('#').next().unwrap_or(text));
                let Some(role) = owner.and_then(|owner| roles.get(&owner).copied()) else { continue };
                let target = *resolved.entry(*target).or_insert_with(|| self.declared(*target));
                if owner != Some(target) {
                    users.entry(target).or_default().push(User { from: *from, kind: *kind, role });
                }
            }
        }
        for found in users.values_mut() {
            found.sort_by_key(|user| (self.index.names.text(user.from), user.kind, user.role));
            found.dedup();
        }
        users
    }

    fn declared(&self, target: Symbol) -> Symbol {
        let Some((owner, signature)) = self.index.names.text(target).split_once('#') else { return target };
        if self.members.contains_key(&target) || signature.starts_with('<') {
            return target;
        }
        let Some(owner) = self.index.names.find(owner) else { return target };
        let found = self.supertypes(owner).into_iter().find_map(|supertype| {
            let member = self.index.names.find(&format!("{}#{signature}", self.index.names.text(supertype)))?;
            self.members.contains_key(&member).then_some(member)
        });
        found.unwrap_or(target)
    }

    fn supertypes(&self, name: Symbol) -> Vec<Symbol> {
        self.walk(name, |name| self.type_of(name).map_or(&[][..], |found| &found.supertypes))
    }

    pub fn subtypes(&self, name: Symbol) -> Answer<Vec<Symbol>> {
        let below = self.walk(name, |name| self.subtypes.get(&name).map_or(&[][..], Vec::as_slice));
        self.answer(name, below)
    }

    fn walk<'b>(&'b self, from: Symbol, next: impl Fn(Symbol) -> &'b [Symbol]) -> Vec<Symbol> {
        let (mut found, mut seen, mut at) = (Vec::new(), HashSet::from([from]), 0);
        let mut current = from;
        loop {
            found.extend(next(current).iter().filter(|name| seen.insert(**name)));
            let Some(name) = found.get(at) else { return found };
            (current, at) = (*name, at + 1);
        }
    }

    pub fn type_of(&self, name: Symbol) -> Option<&'a Type> {
        self.types.get(&name).copied().flatten().map(|(_, found)| found)
    }

    fn owner_of(&self, symbol: Symbol) -> Option<Symbol> {
        let text = self.index.names.text(symbol);
        self.index.names.find(text.split('#').next().unwrap_or(text))
    }

    fn answer<T>(&self, symbol: Symbol, value: T) -> Answer<T> {
        let owner = self.owner_of(symbol);
        match owner.and_then(|owner| self.types.get(&owner)) {
            None => Answer::Unknown("not a type of the build".into()),
            Some(None) => Answer::Unknown("two modules declare the type".into()),
            Some(Some((module, _))) => match self.blind.get(*module) {
                Some(why) => Answer::Unknown(why.clone()),
                None => Answer::Known(value),
            },
        }
    }

    pub fn users(&self, symbol: Symbol) -> Answer<&[User]> {
        if self.members.get(&symbol).is_some_and(|member| member.constant) {
            return Answer::Unknown("a compile-time constant is copied into its readers".into());
        }
        self.answer(symbol, self.users.get(&symbol).map_or(&[][..], Vec::as_slice))
    }

    pub fn overriders(&self, method: Symbol) -> Answer<Vec<Symbol>> {
        let found = self.overriding(method, |owner| self.walk(owner, |name| self.subtypes.get(&name).map_or(&[][..], Vec::as_slice)));
        self.answer(method, found)
    }

    pub fn overridden(&self, method: Symbol) -> Vec<Symbol> {
        self.overriding(method, |owner| self.supertypes(owner))
    }

    fn overriding(&self, method: Symbol, related: impl Fn(Symbol) -> Vec<Symbol>) -> Vec<Symbol> {
        let Some((owner, signature)) = self.index.names.text(method).split_once('#') else { return Vec::new() };
        let Some(end) = signature.find(')') else { return Vec::new() };
        let kept = |member: &Member| member.access & (PRIVATE | STATIC) == 0;
        if signature.starts_with('<') || !self.members.get(&method).is_some_and(|member| kept(member)) {
            return Vec::new();
        }
        let package = |name: &str| name.rsplit_once('/').map(|(package, _)| package.to_string());
        let package_private = self.members[&method].access & PUBLIC_OR_PROTECTED == 0;
        let Some(owner_name) = self.index.names.find(owner) else { return Vec::new() };
        let mut found = Vec::new();
        for other in related(owner_name) {
            if package_private && package(self.index.names.text(other)) != package(owner) {
                continue;
            }
            let prefix = format!("{}#{}", self.index.names.text(other), &signature[..=end]);
            let members = self.type_of(other).map_or(&[][..], |found| &found.members);
            let matching = members.iter().filter(|member| kept(member) && self.index.names.text(member.name).starts_with(&prefix));
            found.extend(matching.map(|member| member.name).take(1));
        }
        found
    }

    pub fn extends_outside(&self, name: Symbol) -> bool {
        let mut all = vec![name];
        all.extend(self.supertypes(name));
        let outside = |supertype: &Symbol| self.type_of(*supertype).is_none() && self.index.names.text(*supertype) != "java/lang/Object";
        all.iter().filter_map(|name| self.type_of(*name)).any(|found| found.supertypes.iter().any(outside))
    }

    pub fn published(&self, symbol: Symbol) -> Answer<bool> {
        let Some((module, _)) = self.owner_of(symbol).and_then(|owner| self.types.get(&owner).copied().flatten()) else {
            return Answer::Unknown("not a type of the build".into());
        };
        let Some(published) = self.index.modules[module].published else {
            return Answer::Unknown("the build did not say whether the module is published".into());
        };
        let open = |access: u32| access & PUBLIC_OR_PROTECTED != 0;
        let mut visible = self.members.get(&symbol).is_none_or(|member| open(member.access));
        let (mut at, mut seen) = (self.owner_of(symbol), BTreeSet::new());
        while let Some(found) = at.filter(|name| seen.insert(*name)).and_then(|name| self.type_of(name)) {
            visible &= open(found.access);
            at = found.enclosing;
        }
        Answer::Known(published && visible)
    }

    pub fn named(&self, symbol: Symbol) -> bool {
        let text = self.index.names.text(symbol);
        let (owner, member) = text.split_once('#').map_or((text, None), |(owner, member)| (owner, Some(member)));
        let simple = member.map(|member| member.split(['(', ':']).next().unwrap_or(member));
        let dotted = owner.replace(['/', '$'], ".");
        let spellings = match simple {
            Some(name) => vec![name.to_string(), format!("{dotted}#{name}"), format!("{dotted}.{name}")],
            None => vec![dotted, owner.replace('/', ".")],
        };
        let ids: Vec<Symbol> = spellings.iter().filter_map(|spelling| self.index.names.find(spelling)).collect();
        self.index.modules.values().any(|module: &Module| ids.iter().any(|id| module.named.contains(id)))
    }

    pub fn blind(&self, module: &str) -> Option<&str> {
        self.blind.get(module).map(String::as_str)
    }
}

fn blind(index: &Index, plan: &[Planned]) -> HashMap<String, String> {
    let mut needs: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for module in plan {
        needs.entry(&module.id).or_default().extend(module.needs.iter().map(String::as_str));
    }
    for (id, module) in &index.modules {
        needs.entry(id).or_default().extend(module.needs.iter().map(String::as_str));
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
