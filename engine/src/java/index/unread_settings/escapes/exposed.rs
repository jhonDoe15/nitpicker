use super::super::shapes::Shapes;
use super::super::shapes::binding::understood_name;
use crate::java::bytecode::class::{ACC_RECORD, ACC_SYNTHETIC};
use crate::java::index::query::{Answer, View};
use crate::java::index::summary::{Kind, Member, Role, Symbol};
use std::collections::{BTreeSet, HashMap, HashSet};

const PUBLIC: u32 = 0x0001;
const BEAN: &str = "org/springframework/context/annotation/Bean";

#[derive(Default)]
pub struct Exposed {
    pub tracked: HashSet<Symbol>,
    pub holders: BTreeSet<(Symbol, Symbol)>,
    pub escaped: HashSet<Symbol>,
}

type Givers<'a> = HashMap<Symbol, Vec<(Symbol, &'a Member)>>;

fn given(view: &View, member: &Member) -> Option<Symbol> {
    let (_, signature) = view.index.names.text(member.name).split_once('#')?;
    let field = || signature.split_once(':').filter(|(name, _)| !name.contains('('));
    let desc = signature.split_once("()").or_else(field)?.1;
    let name = desc.strip_prefix('L')?.strip_suffix(';')?;
    view.index.names.find(name).filter(|name| view.type_of(*name).is_some())
}

fn givers<'a>(view: &View<'a>) -> Givers<'a> {
    let mut found = Givers::new();
    for owner in view
        .index
        .modules
        .values()
        .flat_map(|module| &module.types)
        .filter(|found| found.role != Role::Test)
    {
        for member in owner
            .members
            .iter()
            .filter(|member| member.access & (PUBLIC | ACC_SYNTHETIC) == PUBLIC)
        {
            if let Some(kind) = given(view, member) {
                found.entry(kind).or_default().push((owner.name, member));
            }
        }
    }
    found
}

fn handed_to_framework(view: &View, member: &Member) -> bool {
    member.annotations.iter().any(|annotation| {
        let name = view.index.names.text(*annotation);
        name != BEAN && !understood_name(&format!("L{name};"))
    })
}

fn is_accessor(view: &View, owner: Symbol, member: &Member) -> bool {
    let text = view.index.names.text(member.name);
    let signature = text.split_once('#').map_or("", |(_, signature)| signature);
    let name = signature.split(['(', ':']).next().unwrap_or(signature);
    let record = view.type_of(owner).is_some_and(|found| found.access & ACC_RECORD != 0);
    record || !text.contains('(') || name.starts_with("get") || name.starts_with("is")
}

fn is_read(view: &View, member: &Member) -> bool {
    let is_method = view.index.names.text(member.name).contains('(');
    let users = if is_method {
        view.getter_users(member.name)
    } else {
        view.users(member.name)
    };
    matches!(users, Answer::Known(users)
        if users.iter().any(|user| user.role != Role::Test && user.kind != Kind::Write))
}

impl Exposed {
    pub fn read(view: &View, shapes: &Shapes) -> Exposed {
        let mut exposed = Exposed {
            holders: shapes.holders.clone(),
            ..Exposed::default()
        };
        let givers = givers(view);
        let mut pending: Vec<Symbol> = shapes.types.keys().copied().collect();
        while let Some(name) = pending.pop() {
            if !exposed.tracked.insert(name) {
                continue;
            }
            if let Answer::Known(below) = view.subtypes(name) {
                let shipped = |below: &Symbol| view.type_of(*below).is_some_and(|found| found.role != Role::Test);
                for subtype in below.into_iter().filter(shipped) {
                    exposed.holders.extend([(name, subtype), (subtype, name)]);
                    pending.push(subtype);
                }
            } else {
                exposed.escaped.insert(name);
            }
            if !shapes.types.contains_key(&name) {
                let parents = view
                    .ancestors(name)
                    .into_iter()
                    .filter(|parent| view.type_of(*parent).is_some());
                for parent in parents {
                    exposed.holders.insert((parent, name));
                    pending.push(parent);
                }
            }
            for (owner, member) in givers.get(&name).into_iter().flatten() {
                if handed_to_framework(view, member) {
                    exposed.escaped.insert(name);
                } else if shapes.types.contains_key(owner) {
                    exposed.holders.insert((*owner, name));
                } else if is_accessor(view, *owner, member) {
                    if is_read(view, member) {
                        exposed.holders.insert((*owner, name));
                        pending.push(*owner);
                    } else {
                        exposed.escaped.insert(name);
                    }
                }
            }
        }
        exposed
    }
}
