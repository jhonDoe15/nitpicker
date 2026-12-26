use super::store::{Index, Module};
use super::summary::{Kind, Member, Role, Symbol, Type};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap, HashSet};

mod getters;
mod graph;
mod open;

const PUBLIC_OR_PROTECTED: u32 = 0x0001 | 0x0004;
const PRIVATE: u32 = 0x0002;
const STATIC: u32 = 0x0008;
const INTERFACE: u32 = 0x0200;
const ABSTRACT: u32 = 0x0400;
const CALLED_BY_THE_PLATFORM: [&str; 11] = [
    "equals(Ljava/lang/Object;)Z",
    "hashCode()I",
    "toString()Ljava/lang/String;",
    "clone()Ljava/lang/Object;",
    "finalize()V",
    "main([Ljava/lang/String;)V",
    "readObject(Ljava/io/ObjectInputStream;)V",
    "writeObject(Ljava/io/ObjectOutputStream;)V",
    "readObjectNoData()V",
    "readResolve()Ljava/lang/Object;",
    "writeReplace()Ljava/lang/Object;",
];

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
    bridges: HashMap<Symbol, Symbol>,
    users: HashMap<Symbol, Vec<User>>,
    subtypes: HashMap<Symbol, Vec<Symbol>>,
    overrides: HashMap<Symbol, BTreeSet<Symbol>>,
    overriders: HashMap<Symbol, BTreeSet<Symbol>>,
    mentions: HashMap<Symbol, Vec<(Symbol, u8)>>,
    referring: HashMap<Symbol, HashSet<Symbol>>,
    blind: HashMap<String, String>,
}

impl<'a> View<'a> {
    pub fn new(index: &'a Index, plan: &[Planned]) -> View<'a> {
        let mut view = View {
            index,
            types: HashMap::new(),
            members: HashMap::new(),
            bridges: HashMap::new(),
            users: HashMap::new(),
            subtypes: HashMap::new(),
            overrides: HashMap::new(),
            overriders: HashMap::new(),
            mentions: HashMap::new(),
            referring: HashMap::new(),
            blind: graph::blind(index, plan),
        };
        view.declare();
        view.relate_overrides();
        view.resolve_users();
        view
    }

    fn declare(&mut self) {
        for (id, module) in &self.index.modules {
            for found in &module.types {
                self.types
                    .entry(found.name)
                    .and_modify(|known| *known = None)
                    .or_insert(Some((id.as_str(), found)));
                self.members
                    .extend(found.members.iter().map(|member| (member.name, member)));
                self.bridges.extend(found.bridges.iter().copied());
                for supertype in &found.supertypes {
                    self.subtypes.entry(*supertype).or_default().push(found.name);
                }
            }
            for ((word, file), count) in &module.mentioned {
                self.mentions.entry(*word).or_default().push((*file, *count));
            }
        }
        let names = &self.index.names;
        for found in self.subtypes.values_mut() {
            found.sort_by_key(|name| names.text(*name));
            found.dedup();
        }
    }

    pub fn subtypes(&self, name: Symbol) -> Answer<Vec<Symbol>> {
        self.answer(name, self.below(name))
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
            Some(None) => Answer::Unknown("the type is declared twice".into()),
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
        let found = self.users.get(&symbol).map_or(&[][..], Vec::as_slice);
        if found.is_empty()
            && let Some(why) = self.unseen(symbol)
        {
            return Answer::Unknown(why.into());
        }
        self.answer(symbol, found)
    }

    fn unseen(&self, symbol: Symbol) -> Option<&'static str> {
        let text = self.index.names.text(symbol);
        let owner = self.owner_of(symbol)?;
        let Some((_, signature)) = text.split_once('#') else {
            return self
                .mentioned(owner)
                .then_some("named in a source that the class files show no use in");
        };
        if CALLED_BY_THE_PLATFORM.contains(&signature) {
            return Some("the platform calls it");
        }
        let virtual_method = signature.contains('(')
            && !signature.starts_with('<')
            && self
                .members
                .get(&symbol)
                .is_some_and(|member| member.access & PUBLIC_OR_PROTECTED != 0 && member.access & STATIC == 0);
        (virtual_method && self.extends_outside(owner)).then_some("it may override a method outside the build")
    }

    fn mentioned(&self, name: Symbol) -> bool {
        let Some(found) = self.type_of(name) else { return false };
        let text = self.index.names.text(name);
        let simple = text.rsplit(['/', '$']).next().unwrap_or(text);
        let Some(word) = self.index.names.find(simple) else {
            return false;
        };
        let own = found.source.as_ref().map(|path| path.to_string_lossy());
        let top = own
            .as_ref()
            .is_some_and(|path| path.ends_with(&format!("{simple}.java")));
        let referring = self.referring.get(&name);
        self.mentions.get(&word).into_iter().flatten().any(|(file, count)| {
            let path = self.index.names.text(*file);
            if own.as_deref() == Some(path) {
                !top && *count > 1
            } else {
                !referring.is_some_and(|files| files.contains(file))
            }
        })
    }

    pub fn overriders(&self, method: Symbol) -> Answer<Vec<Symbol>> {
        self.answer(
            method,
            self.overriders.get(&method).into_iter().flatten().copied().collect(),
        )
    }

    pub fn overridden(&self, method: Symbol) -> Vec<Symbol> {
        self.overrides.get(&method).into_iter().flatten().copied().collect()
    }

    pub fn extends_outside(&self, name: Symbol) -> bool {
        let mut all = vec![name];
        all.extend(self.above(name));
        let outside = |supertype: &Symbol| {
            self.type_of(*supertype).is_none() && self.index.names.text(*supertype) != "java/lang/Object"
        };
        all.iter()
            .filter_map(|name| self.type_of(*name))
            .any(|found| found.supertypes.iter().any(outside))
    }

    pub fn published(&self, symbol: Symbol) -> Answer<bool> {
        let Some(owner) = self.owner_of(symbol).filter(|owner| self.type_of(*owner).is_some()) else {
            return Answer::Unknown("not a type of the build".into());
        };
        let open = |access: u32| access & PUBLIC_OR_PROTECTED != 0;
        if !self.members.get(&symbol).is_none_or(|member| open(member.access)) {
            return Answer::Known(false);
        }
        let mut through = vec![owner];
        if symbol != owner {
            through.extend(self.below(owner));
        }
        let mut unsaid = false;
        for name in through {
            let Some((module, _)) = self.types.get(&name).copied().flatten() else {
                continue;
            };
            if !self.visible(name) {
                continue;
            }
            match self.index.modules[module].published {
                Some(true) => return Answer::Known(true),
                Some(false) => {}
                None => unsaid = true,
            }
        }
        if unsaid {
            return Answer::Unknown("the build did not say whether the module is published".into());
        }
        self.answer(symbol, false)
    }

    fn visible(&self, name: Symbol) -> bool {
        let (mut at, mut seen) = (Some(name), BTreeSet::new());
        while let Some(found) = at.filter(|name| seen.insert(*name)).and_then(|name| self.type_of(name)) {
            if found.access & PUBLIC_OR_PROTECTED == 0 {
                return false;
            }
            at = found.enclosing;
        }
        true
    }

    pub fn named(&self, symbol: Symbol) -> bool {
        let text = self.index.names.text(symbol);
        let (owner, member) = text
            .split_once('#')
            .map_or((text, None), |(owner, member)| (owner, Some(member)));
        let simple = member.map(|member| member.split(['(', ':']).next().unwrap_or(member));
        let dotted = owner.replace(['/', '$'], ".");
        let spellings = match simple {
            Some(name) => vec![name.to_string(), format!("{dotted}#{name}"), format!("{dotted}.{name}")],
            None => vec![dotted, owner.replace('/', ".")],
        };
        let ids: Vec<Symbol> = spellings
            .iter()
            .filter_map(|spelling| self.index.names.find(spelling))
            .collect();
        self.index
            .modules
            .values()
            .any(|module: &Module| ids.iter().any(|id| module.named.contains(id)))
    }

    pub fn blind(&self, module: &str) -> Option<&str> {
        self.blind.get(module).map(String::as_str)
    }
}
