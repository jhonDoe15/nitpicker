use crate::java::bytecode::class::{ACC_DEPRECATED, ACC_ENUM, ACC_STATIC, ClassFile, Field, Options};
use crate::java::index::query::View;
use crate::java::index::summary::{Role, Symbol, Type};
use binding::{binds, dashed, getters, understood};
use std::collections::{BTreeMap, BTreeSet};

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

pub struct Property {
    pub field: String,
    pub keys: Vec<Key>,
    pub bound: bool,
}

pub struct Shape {
    pub class: ClassFile,
    pub properties: Vec<Property>,
}

#[derive(Default)]
pub struct Shapes {
    pub types: BTreeMap<Symbol, Shape>,
    pub holders: BTreeSet<(Symbol, Symbol)>,
    pub containers: BTreeMap<String, BTreeSet<Symbol>>,
}

pub fn load(found: &Type, name: &str) -> Option<ClassFile> {
    let bytes = std::fs::read(found.folder.join(format!("{name}.class"))).ok()?;
    ClassFile::read(&bytes, Options { skip_frames: true, ..Options::default() }).ok()
}

fn part_types(view: &View, field: &Field) -> (Vec<Symbol>, bool) {
    let text = field.signature.as_deref().unwrap_or(&field.desc);
    let found = crate::java::index::summary::class_names(text);
    let bean = |name: &Symbol| view.type_of(*name).is_some_and(|found| found.access & (ACC_ENUM | INTERFACE) == 0);
    let parts: Vec<Symbol> = found.iter().filter_map(|name| view.index.names.find(name)).filter(bean).collect();
    let direct = parts.len() == 1 && field.desc.strip_prefix('L').and_then(|desc| desc.strip_suffix(';')) == Some(view.index.names.text(parts[0]));
    (parts, direct)
}

impl Shapes {
    pub fn read(view: &View) -> Shapes {
        let mut shapes = Shapes::default();
        for module in view.index.modules.values() {
            for (name, prefix) in &module.settings.bound {
                let prefix = view.index.names.text(*prefix);
                shapes.bind(view, *name, &Key { text: prefix.to_string(), prefix: prefix.len() }, &mut Vec::new());
            }
        }
        shapes
    }

    fn bind(&mut self, view: &View, name: Symbol, prefix: &Key, open: &mut Vec<Symbol>) {
        if open.contains(&name) || open.len() >= MAX_DEPTH {
            return;
        }
        open.push(name);
        for owner in std::iter::once(name).chain(view.ancestors(name)) {
            if view.type_of(owner).is_none_or(|found| found.role != Role::Main || found.access & INTERFACE != 0) {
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
        if !self.types.contains_key(&name) {
            let class = view.type_of(name).and_then(|found| load(found, view.index.names.text(name)));
            let Some(class) = class else { return Vec::new() };
            self.types.insert(name, Shape { properties: properties(&class), class });
        }
        let Some(shape) = self.types.get_mut(&name) else { return Vec::new() };
        let mut nested = Vec::new();
        for field in shape.class.fields.iter().filter(|field| field.access & ACC_STATIC == 0) {
            let dot = if above.text.is_empty() { "" } else { "." };
            let key = Key { text: format!("{}{dot}{}", above.text, dashed(&field.name)), prefix: above.prefix };
            let (parts, direct) = part_types(view, field);
            if parts.is_empty() {
                let property = shape.properties.iter_mut().find(|property| *property.field == *field.name);
                if let Some(property) = property.filter(|found| found.keys.len() < MAX_KEYS && !found.keys.contains(&key)) {
                    property.keys.push(key);
                }
                continue;
            }
            for part in parts {
                if !direct {
                    for getter in getters(&field.name) {
                        let getter = format!("{}#{getter}(){}", shape.class.name, field.desc);
                        self.containers.entry(getter).or_default().insert(part);
                    }
                    let kept = format!("{}#{}:{}", shape.class.name, field.name, field.desc);
                    self.containers.entry(kept).or_default().insert(part);
                }
                let text = if direct { key.text.clone() } else { format!("{}[]", key.text) };
                nested.push((part, Key { text, ..key }));
            }
        }
        nested
    }
}

fn properties(class: &ClassFile) -> Vec<Property> {
    let annotations = class.visible_annotations.iter().chain(&class.invisible_annotations);
    let clear = class.access & ACC_DEPRECATED == 0
        && annotations.into_iter().all(|annotation| understood(annotation) || annotation.desc.starts_with(SPRING));
    let fields = class.fields.iter().filter(|field| field.access & ACC_STATIC == 0);
    fields
        .map(|field| Property {
            field: field.name.to_string(),
            keys: Vec::new(),
            bound: clear && binds(class, &field.name, &field.desc),
        })
        .collect()
}
