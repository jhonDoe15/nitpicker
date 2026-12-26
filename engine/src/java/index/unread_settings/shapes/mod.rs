use crate::java::bytecode::class::{ACC_DEPRECATED, ACC_ENUM, ACC_STATIC, ClassFile, Field, Options};
use crate::java::index::query::View;
use crate::java::index::summary::{Role, Symbol, Type, squashed};
use binding::{binds, dashed, getters, understood};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub mod binding;
pub mod printing;

const INTERFACE: u32 = 0x0200;
const MAX_DEPTH: usize = 12;
const MAX_KEYS: usize = 64;
const SPRING: &str = "Lorg/springframework/";

#[derive(Clone, PartialEq)]
pub struct Key {
    pub text: String,
    pub prefix: usize,
}

impl Key {
    /// The key of a field of the type that has this key.
    fn child(&self, field: &Field) -> Key {
        let dot = if self.text.is_empty() { "" } else { "." };
        Key {
            text: format!("{}{dot}{}", self.text, dashed(&field.name)),
            prefix: self.prefix,
        }
    }
}

pub struct Property {
    pub field: String,
    pub keys: Vec<Key>,
    pub bound: bool,
}

pub struct Shape {
    pub class: ClassFile,
    pub properties: Vec<Property>,
}

pub type Bound<'s> = (Symbol, &'s str);

pub struct Shared<'s> {
    open: &'s [String],
    owners: HashMap<String, BTreeSet<Bound<'s>>>,
}

impl Shared<'_> {
    pub fn elsewhere(&self, key: &Key, unread: &BTreeSet<Bound>) -> bool {
        let whole = squashed(&key.text);
        let above = key.text.match_indices('.').map(|(at, _)| squashed(&key.text[..at]));
        self.open.iter().any(|prefix| whole.starts_with(prefix.as_str()))
            || self
                .owners
                .get(&whole)
                .is_some_and(|owners| !owners.iter().all(|owner| unread.contains(owner)))
            || above.into_iter().any(|start| self.owners.contains_key(&start))
    }
}

#[derive(Default)]
pub struct Shapes {
    pub types: BTreeMap<Symbol, Shape>,
    pub holders: BTreeSet<(Symbol, Symbol)>,
    pub containers: BTreeMap<String, BTreeSet<Symbol>>,
    open: Vec<String>,
    visits: BTreeMap<Symbol, usize>,
}

pub fn load(found: &Type, name: &str) -> Option<ClassFile> {
    let bytes = std::fs::read(found.folder.join(format!("{name}.class"))).ok()?;
    ClassFile::read(
        &bytes,
        Options {
            skip_frames: true,
            ..Options::default()
        },
    )
    .ok()
}

fn keep(properties: &mut [Property], field: &Field, key: Key) {
    let property = properties.iter_mut().find(|property| *property.field == *field.name);
    if let Some(property) = property.filter(|found| !found.keys.contains(&key)) {
        property.keys.push(key);
    }
}

/// Notes that a field and its getters give a container of the parts.
fn contain(containers: &mut BTreeMap<String, BTreeSet<Symbol>>, class: &str, field: &Field, parts: &[Symbol]) {
    let getters = getters(&field.name).into_iter();
    let getters = getters.map(|getter| format!("{class}#{getter}(){}", field.desc));
    for giver in getters.chain([format!("{class}#{}:{}", field.name, field.desc)]) {
        containers.entry(giver).or_default().extend(parts);
    }
}

fn part_types(view: &View, field: &Field) -> (Vec<Symbol>, bool) {
    let text = field.signature.as_deref().unwrap_or(&field.desc);
    let found = crate::java::index::summary::class_names(text);
    let bean = |name: &Symbol| {
        view.type_of(*name)
            .is_some_and(|found| found.access & (ACC_ENUM | INTERFACE) == 0)
    };
    let parts: Vec<Symbol> = found
        .iter()
        .filter_map(|name| view.index.names.find(name))
        .filter(bean)
        .collect();
    let desc = field.desc.strip_prefix('L').and_then(|desc| desc.strip_suffix(';'));
    let direct = parts.len() == 1 && desc == Some(view.index.names.text(parts[0]));
    (parts, direct)
}

impl Shapes {
    pub fn read(view: &View) -> Shapes {
        let mut shapes = Shapes::default();
        for module in view.index.modules.values() {
            for (name, prefix) in &module.settings.bound {
                let prefix = view.index.names.text(*prefix);
                shapes.bind(
                    view,
                    *name,
                    &Key {
                        text: prefix.to_string(),
                        prefix: prefix.len(),
                    },
                    &mut Vec::new(),
                );
            }
        }
        shapes
    }

    pub fn is_settled(&self, name: Symbol) -> bool {
        self.visits.get(&name).is_none_or(|visits| *visits < MAX_KEYS)
    }

    pub fn shared(&self) -> Shared<'_> {
        let mut shared = Shared {
            open: &self.open,
            owners: HashMap::new(),
        };
        for (name, shape) in &self.types {
            for (property, key) in shape
                .properties
                .iter()
                .flat_map(|one| one.keys.iter().map(move |key| (one, key)))
            {
                shared
                    .owners
                    .entry(squashed(&key.text))
                    .or_default()
                    .insert((*name, property.field.as_str()));
            }
        }
        shared
    }

    fn bind(&mut self, view: &View, name: Symbol, prefix: &Key, open: &mut Vec<Symbol>) {
        let visits = self.visits.entry(name).or_default();
        if open.contains(&name) || open.len() >= MAX_DEPTH || *visits >= MAX_KEYS {
            return;
        }
        *visits += 1;
        if !view.only_known_parents(name) {
            self.open.push(squashed(&prefix.text));
        }
        open.push(name);
        for owner in std::iter::once(name).chain(view.ancestors(name)) {
            if view
                .type_of(owner)
                .is_none_or(|found| found.role != Role::Main || found.access & INTERFACE != 0)
            {
                continue;
            }
            if owner != name {
                self.holders.extend([(name, owner), (owner, name)]);
            }
            for (part, key) in self.keys(view, owner, prefix) {
                self.holders.insert((owner, part));
                self.bind(view, part, &key, open);
            }
        }
        open.pop();
    }

    fn keys(&mut self, view: &View, name: Symbol, above: &Key) -> Vec<(Symbol, Key)> {
        if let Entry::Vacant(entry) = self.types.entry(name) {
            let class = view
                .type_of(name)
                .and_then(|found| load(found, view.index.names.text(name)));
            let Some(class) = class else { return Vec::new() };
            entry.insert(Shape {
                properties: properties(&class),
                class,
            });
        }
        let Some(shape) = self.types.get_mut(&name) else {
            return Vec::new();
        };
        let mut nested = Vec::new();
        let written = |field: &&Field| field.access & ACC_STATIC == 0 && reached(&shape.class, field);
        for field in shape.class.fields.iter().filter(written) {
            let key = above.child(field);
            let (parts, direct) = part_types(view, field);
            if parts.is_empty() {
                keep(&mut shape.properties, field, key);
                continue;
            }
            if !direct {
                contain(&mut self.containers, &shape.class.name, field, &parts);
            }
            let mark = if direct { "" } else { "[]" };
            let key = Key {
                text: format!("{}{mark}", key.text),
                ..key
            };
            nested.extend(parts.into_iter().map(|part| (part, key.clone())));
        }
        nested
    }
}

fn reached(class: &ClassFile, field: &Field) -> bool {
    let read = |name: &str| getters(&field.name).iter().any(|getter| getter == name);
    binds(class, &field.name, &field.desc)
        || class
            .methods
            .iter()
            .any(|method| method.desc.starts_with("()") && read(&method.name))
}

fn properties(class: &ClassFile) -> Vec<Property> {
    let annotations = class.visible_annotations.iter().chain(&class.invisible_annotations);
    let clear = class.access & ACC_DEPRECATED == 0
        && annotations
            .into_iter()
            .all(|annotation| understood(annotation) || annotation.desc.starts_with(SPRING));
    let fields = class.fields.iter().filter(|field| field.access & ACC_STATIC == 0);
    fields
        .map(|field| Property {
            field: field.name.to_string(),
            keys: Vec::new(),
            bound: clear && binds(class, &field.name, &field.desc),
        })
        .collect()
}
