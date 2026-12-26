use super::{Found, Held, Method, Shape};
use crate::repeated::Reach;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Project {
    pub shapes: HashMap<String, Shape>,
    methods: HashMap<String, HashMap<String, Vec<Method>>>,
    functions: HashMap<String, Option<Held>>,
    declared: HashSet<String>,
    twice: HashSet<String>,
    read_through: HashSet<String>,
    traits: HashMap<String, Reach>,
    changing: HashSet<String>,
}

impl Project {
    pub fn of(read: Vec<Found>) -> Project {
        let mut project = Project::default();
        let mut copied = HashSet::new();
        for found in read {
            for shape in found.shapes {
                project.declare(&shape.id);
                project.shapes.insert(shape.id.clone(), shape);
            }
            for path in found.constants {
                project.declare(&path);
            }
            for (path, returns) in found.functions {
                project.declare(&path);
                project.functions.insert(path, returns);
            }
            for (owner, method) in found.methods {
                project
                    .methods
                    .entry(owner)
                    .or_default()
                    .entry(method.name.clone())
                    .or_default()
                    .push(method);
            }
            for held in found.traits {
                project.changing.extend(held.changing);
                project.traits.insert(held.id, held.reach);
            }
            copied.extend(found.copied);
            project.read_through.extend(found.read_through);
        }
        let Project {
            shapes,
            functions,
            methods,
            twice,
            ..
        } = &mut project;
        shapes.retain(|id, _| !twice.contains(id));
        functions.retain(|id, _| !twice.contains(id));
        for owner in copied {
            for method in methods
                .get_mut(&owner)
                .into_iter()
                .flat_map(HashMap::values_mut)
                .flatten()
            {
                method.changes &= !method.consumes;
            }
        }
        project
    }

    fn declare(&mut self, id: &str) {
        if !self.declared.insert(id.to_string()) {
            self.twice.insert(id.to_string());
        }
    }

    pub fn ambiguous(&self, path: &str) -> bool {
        let owner = path.rsplit_once("::").map_or("", |(owner, _)| owner);
        self.twice.contains(path) || self.twice.contains(owner)
    }

    pub fn holds(&self, held: &Held) -> bool {
        held.wraps == 0 && self.shapes.contains_key(&held.id)
    }

    pub fn reads_through(&self, held: &Held) -> bool {
        self.read_through.contains(&held.id)
    }

    fn named(&self, owner: &str, name: &str) -> &[Method] {
        self.methods
            .get(owner)
            .and_then(|methods| methods.get(name))
            .map_or(&[], Vec::as_slice)
    }

    pub fn declares(&self, owner: &str, name: &str) -> bool {
        !self.named(owner, name).is_empty()
    }

    pub fn method(&self, owner: &str, name: &str) -> Option<&Method> {
        let named = self.named(owner, name);
        let own: Vec<&Method> = named.iter().filter(|method| !method.in_trait).collect();
        match (own.as_slice(), named) {
            ([only], _) => Some(*only),
            ([], [only]) => Some(only),
            _ => None,
        }
    }

    pub fn unclear(&self, owner: &str, name: &str) -> bool {
        self.declares(owner, name) && self.method(owner, name).is_none()
    }

    pub fn may_change(&self, owner: &str, name: &str) -> bool {
        match self.named(owner, name) {
            [] => self.trait_changes(name),
            named => named.iter().any(|method| method.changes),
        }
    }

    pub fn trait_changes(&self, name: &str) -> bool {
        self.changing.contains(name)
    }

    pub fn trait_reach(&self, id: &str) -> Reach {
        self.traits.get(id).cloned().unwrap_or(Reach::Everywhere)
    }

    pub fn returns(&self, function: &str) -> Option<Held> {
        self.functions.get(function).cloned().flatten()
    }
}
