use super::query::{Answer, View};
use super::summary::{Kind, Role, Symbol};
use crate::java::bytecode::class::{ACC_DEPRECATED, Field, Method};
use escapes::Escapes;
use serde_json::{Value, json};
use shapes::binding::{getters, setter, understood};
use shapes::printing::describes;
use shapes::{Bound, Property, Shape, Shapes};
use std::collections::BTreeSet;

mod escapes;
mod names;
mod place;
mod shapes;

const RULE: &str = "structure/unread-setting";

pub fn unread_settings(view: &View) -> Vec<Value> {
    if !view.whole() {
        return Vec::new();
    }
    let shapes = Shapes::read(view);
    let mut found: Vec<(&Property, Symbol)> = Vec::new();
    for (name, shape) in &shapes.types {
        let read = |property: &Property| used(view, shape, &property.field) == Some(true);
        if !closed(view, *name) || !shapes.is_settled(*name) || !shape.properties.iter().any(read) {
            continue;
        }
        let unread = shape.properties.iter().filter(|property| unread(view, shape, property));
        found.extend(unread.map(|property| (property, *name)));
    }
    if found.is_empty() {
        return Vec::new();
    }
    let escapes = Escapes::read(view, &shapes);
    let mentioned = names::Mentioned::read(view);
    let shared = shapes.shared();
    found.retain(|(property, owner)| !escapes.escaped(*owner) && !mentioned.names(property));
    let unread: BTreeSet<Bound> = found
        .iter()
        .map(|(property, owner)| (*owner, property.field.as_str()))
        .collect();
    let mut rows: Vec<Value> = found
        .into_iter()
        .filter(|(property, _)| !property.keys.iter().any(|key| shared.elsewhere(key, &unread)))
        .filter_map(|(property, owner)| row(view, property, owner))
        .collect();
    rows.sort_by_cached_key(Value::to_string);
    rows
}

fn row(view: &View, property: &Property, owner: Symbol) -> Option<Value> {
    let source = view.type_of(owner)?.source.as_deref()?;
    let class = view.index.names.text(owner);
    let line = place::line(source, class, &property.field)?;
    let symbol = format!("{}#{}", class.replace('/', "."), property.field);
    Some(json!({
        "rule": RULE,
        "source": source,
        "line": line,
        "symbol": symbol,
        "values": { "key": property.keys.first()?.text },
    }))
}

fn closed(view: &View, name: Symbol) -> bool {
    view.type_of(name).is_some_and(|found| found.role == Role::Main)
        && view.published(name) == Answer::Known(false)
        && view.only_known_parents(name)
}

fn unread(view: &View, shape: &Shape, property: &Property) -> bool {
    let field = shape.class.fields.iter().find(|field| *field.name == *property.field);
    let accessors = shape
        .class
        .methods
        .iter()
        .filter(|method| is_getter(method, &property.field) || (*method.name == *setter(&property.field)));
    property.bound
        && !property.keys.is_empty()
        && field.is_some_and(plain_field)
        && accessors.into_iter().all(plain_method)
        && used(view, shape, &property.field) == Some(false)
}

fn plain_field(field: &Field) -> bool {
    field.access & ACC_DEPRECATED == 0
        && field
            .visible_annotations
            .iter()
            .chain(&field.invisible_annotations)
            .all(understood)
}

fn plain_method(method: &Method) -> bool {
    method.access & ACC_DEPRECATED == 0
        && method
            .visible_annotations
            .iter()
            .chain(&method.invisible_annotations)
            .all(understood)
}

fn is_getter(method: &Method, field: &str) -> bool {
    method.desc.starts_with("()") && getters(field).iter().any(|name| *name == *method.name)
}

fn used(view: &View, shape: &Shape, field: &str) -> Option<bool> {
    let names = &view.index.names;
    let owner = &*shape.class.name;
    let declared = shape.class.fields.iter().find(|found| *found.name == *field)?;
    let field_symbol = names.find(&format!("{owner}#{field}:{}", declared.desc))?;
    let Answer::Known(readers) = view.users(field_symbol) else {
        return None;
    };
    let split = |from: Symbol| names.text(from).split_once('#');
    let own = |from: Symbol| {
        split(from)
            .filter(|(class, _)| *class == owner)
            .map(|(_, method)| method)
    };
    let mut called: Vec<&Method> = Vec::new();
    for reader in readers
        .iter()
        .filter(|user| user.role != Role::Test && user.kind != Kind::Write)
    {
        let Some(method) = own(reader.from) else {
            return Some(true);
        };
        if describes(&shape.class, method) {
            continue;
        }
        let mut named = shape.class.methods.iter().filter(|found| *found.name == *method);
        match (named.next(), named.next()) {
            (Some(getter), None) if is_getter(getter, field) => called.push(getter),
            _ => return Some(true),
        }
    }
    for getter in called {
        let getter = names.find(&format!("{owner}#{}{}", getter.name, getter.desc))?;
        let Answer::Known(users) = view.getter_users(getter) else {
            return None;
        };
        let outside = |from: Symbol| own(from).is_none_or(|method| !describes(&shape.class, method));
        if users.iter().any(|user| user.role != Role::Test && outside(user.from)) {
            return Some(true);
        }
    }
    Some(false)
}
