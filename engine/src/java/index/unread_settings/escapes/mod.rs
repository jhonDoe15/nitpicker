use super::shapes::printing::describes;
use super::shapes::{Shapes, load};
use crate::java::index::query::View;
use crate::java::index::summary::{Role, Symbol, class_names};
use exposed::Exposed;
use flow::Flow;
use std::collections::{BTreeSet, HashMap, HashSet};

mod exposed;
mod flow;

pub struct Escapes {
    escaped: HashSet<Symbol>,
}

impl Escapes {
    pub fn read(view: &View, shapes: &Shapes) -> Escapes {
        let Exposed {
            tracked,
            holders,
            mut escaped,
        } = Exposed::read(view, shapes);
        let flow = Flow {
            view,
            tracked: &tracked,
            shapes,
        };
        for name in handling(view, &tracked, shapes) {
            let Some(found) = view.type_of(name).filter(|found| found.role != Role::Test) else {
                continue;
            };
            let Some(class) = load(found, view.index.names.text(name)) else {
                escaped.extend(&tracked);
                break;
            };
            let own = shapes.types.contains_key(&name);
            for method in class
                .methods
                .iter()
                .filter(|method| !own || !describes(&class, &method.name))
            {
                flow.method(&class, method, &mut escaped);
            }
        }
        let mut pending: Vec<Symbol> = escaped.iter().copied().collect();
        while let Some(holder) = pending.pop() {
            for (_, held) in holders.range((holder, 0)..=(holder, Symbol::MAX)) {
                if escaped.insert(*held) {
                    pending.push(*held);
                }
            }
        }
        Escapes { escaped }
    }

    pub fn escaped(&self, name: Symbol) -> bool {
        self.escaped.contains(&name)
    }
}

fn handling(view: &View, tracked: &HashSet<Symbol>, shapes: &Shapes) -> BTreeSet<Symbol> {
    let names = &view.index.names;
    let is_tracked = |name: &str| names.find(name).is_some_and(|name| tracked.contains(&name));
    let mut touching: HashMap<Symbol, bool> = HashMap::new();
    let mut found: BTreeSet<Symbol> = tracked.iter().copied().collect();
    for reference in view.index.modules.values().flat_map(|module| &module.references) {
        let touches = *touching.entry(reference.target).or_insert_with(|| {
            let text = names.text(reference.target);
            let (owner, signature) = text.split_once('#').unwrap_or((text, ""));
            is_tracked(owner)
                || shapes.containers.contains_key(text)
                || class_names(signature.trim_start_matches(|letter| letter != '(' && letter != ':'))
                    .iter()
                    .any(|name| is_tracked(name))
        });
        if touches {
            let from = names.text(reference.from);
            found.extend(names.find(from.split('#').next().unwrap_or(from)));
        }
    }
    found
}
