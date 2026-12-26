use super::items::{Collected, Implementation};
use crate::context::{FileUnits, Member, MemberKind, Type, TypeKind, Visibility};
use std::collections::{HashMap, HashSet};

const ERROR: &str = "Error";

type Key = (String, String);

#[derive(Default)]
struct Known {
    visibility: HashMap<Key, Visibility>,
    homes: HashMap<String, HashSet<String>>,
    errors: HashSet<Key>,
    behaving: HashSet<Key>,
}

impl Known {
    fn of(collected: &[Collected]) -> Known {
        let mut known = Known::default();
        for found in collected {
            for unit in found.declared.iter().filter(|unit| unit.kind != TypeKind::Module) {
                let key = (found.package.clone(), unit.name.clone());
                let seen = known.visibility.entry(key).or_insert(unit.visibility);
                *seen = widest(*seen, unit.visibility);
                known
                    .homes
                    .entry(unit.name.clone())
                    .or_default()
                    .insert(found.package.clone());
            }
        }
        for found in collected {
            for block in &found.implemented {
                let key = known.key(&found.package, &block.name);
                if block.implements.as_deref() == Some(ERROR) {
                    known.errors.insert(key.clone());
                }
                if block.implements.is_none() && !block.members.is_empty() {
                    known.behaving.insert(key);
                }
            }
        }
        known
    }

    fn seen(&self, package: &str, name: &str) -> Visibility {
        self.visibility
            .get(&self.key(package, name))
            .copied()
            .unwrap_or(Visibility::Exported)
    }

    fn key(&self, package: &str, name: &str) -> Key {
        let local = (package.to_string(), name.to_string());
        if self.visibility.contains_key(&local) {
            return local;
        }
        match self
            .homes
            .get(name)
            .filter(|homes| homes.len() == 1)
            .and_then(|homes| homes.iter().next())
        {
            Some(home) => (home.clone(), name.to_string()),
            None => local,
        }
    }
}

fn widest(left: Visibility, right: Visibility) -> Visibility {
    match (left, right) {
        (Visibility::Exported, _) | (_, Visibility::Exported) => Visibility::Exported,
        (Visibility::Module, _) | (_, Visibility::Module) => Visibility::Module,
        _ => Visibility::Hidden,
    }
}

fn capped(owner: Visibility, member: Visibility) -> Visibility {
    match (owner, member) {
        (Visibility::Hidden, _) | (_, Visibility::Hidden) => Visibility::Hidden,
        (Visibility::Module, _) | (_, Visibility::Module) => Visibility::Module,
        _ => Visibility::Exported,
    }
}

fn attach(types: &mut Vec<Type>, block: Implementation, package: &str, known: &Known) {
    let at = types
        .iter()
        .position(|unit| unit.kind == TypeKind::Class && unit.name == block.name);
    let at = at.unwrap_or_else(|| {
        types.push(Type {
            name: block.name.clone(),
            kind: TypeKind::Class,
            line: block.line,
            visibility: known.seen(package, &block.name),
            data: false,
            supertypes: Vec::new(),
            members: Vec::new(),
        });
        types.len() - 1
    });
    types[at].supertypes.extend(block.implements);
    types[at].members.extend(block.members);
}

fn settle(unit: &mut Type, package: &str, known: &Known) {
    let key = known.key(package, &unit.name);
    let plain = unit.kind == TypeKind::Class
        && !known.behaving.contains(&key)
        && unit.members.iter().all(|member| member.kind == MemberKind::Field);
    unit.data = plain || known.errors.contains(&key);
    let owner = unit.visibility;
    for member in &mut unit.members {
        member.visibility = capped(owner, member.visibility);
    }
}

fn unshared(types: &mut [Type]) {
    let mut implementers: HashMap<String, u32> = HashMap::new();
    for unit in types.iter().filter(|unit| unit.kind == TypeKind::Class) {
        let traits: HashSet<&String> = unit.supertypes.iter().collect();
        for name in traits {
            *implementers.entry(name.clone()).or_default() += 1;
        }
    }
    for unit in types.iter_mut().filter(|unit| unit.kind == TypeKind::Class) {
        unit.supertypes.retain(|name| implementers[name] == 1);
    }
}

impl Collected {
    pub fn absorb(&mut self, other: Collected) {
        for unit in other.declared {
            let known = self
                .declared
                .iter_mut()
                .find(|known| known.name == unit.name && known.kind == unit.kind);
            match known {
                Some(known) => {
                    let fresh = |member: &Member| !known.members.iter().any(|seen| seen.name == member.name);
                    let added: Vec<Member> = unit.members.into_iter().filter(fresh).collect();
                    known.members.extend(added);
                }
                None => self.declared.push(unit),
            }
        }
        for mut block in other.implemented {
            let seen: Vec<&str> = self
                .implemented
                .iter()
                .filter(|known| known.name == block.name && known.implements == block.implements)
                .flat_map(|known| known.members.iter().map(|member| member.name.as_str()))
                .collect();
            block.members.retain(|member| !seen.contains(&member.name.as_str()));
            self.implemented.push(block);
        }
    }
}

pub fn units(collected: Vec<Collected>) -> Vec<FileUnits> {
    let known = Known::of(&collected);
    collected
        .into_iter()
        .map(|found| {
            let mut types = found.declared;
            for block in found.implemented {
                attach(&mut types, block, &found.package, &known);
            }
            unshared(&mut types);
            for unit in &mut types {
                settle(unit, &found.package, &known);
            }
            FileUnits {
                file: found.file,
                package: found.package,
                types,
            }
        })
        .filter(|units| !units.types.is_empty())
        .collect()
}
