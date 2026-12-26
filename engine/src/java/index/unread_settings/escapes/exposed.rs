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
            exposed.below(view, name, &mut pending);
            if !shapes.types.contains_key(&name) {
                let mut parents = view.ancestors(name);
                parents.retain(|parent| view.type_of(*parent).is_some());
                exposed.holders.extend(parents.iter().map(|parent| (*parent, name)));
                pending.extend(parents);
            }
            for (owner, member) in givers.get(&name).into_iter().flatten() {
                if handed_to_framework(view, member) {
                    exposed.escaped.insert(name);
                } else if shapes.types.contains_key(owner) {
                    exposed.holders.insert((*owner, name));
                } else if is_accessor(view, *owner, member) {
                    exposed.accessor((*owner, name), is_read(view, member), &mut pending);
                }
            }
        }
        exposed
    }

    /// A member of the owner gives the class out: read elsewhere, what is held around the owner counts too.
    fn accessor(&mut self, (owner, name): (Symbol, Symbol), is_read: bool, pending: &mut Vec<Symbol>) {
        if is_read {
            self.holders.insert((owner, name));
            pending.push(owner);
        } else {
            self.escaped.insert(name);
        }
    }

    fn below(&mut self, view: &View, name: Symbol, pending: &mut Vec<Symbol>) {
        let Answer::Known(mut below) = view.subtypes(name) else {
            self.escaped.insert(name);
            return;
        };
        below.retain(|below| view.type_of(*below).is_some_and(|found| found.role != Role::Test));
        for subtype in &below {
            self.holders.extend([(name, *subtype), (*subtype, name)]);
        }
        pending.extend(below);
    }
}
