//! What a static field of the class being reported holds: what the static initializer stores in it, or, for a
//! field the initializer leaves alone, tainted when a method of the class stores a tainted value in it; the hardened
//! engine takes any field with such a store as tainted. FindSecBugs goes by the order it reads the methods in, so a few
//! reads differ from it (a known difference). After a store a
//! method reads what it stored, which FindSecBugs merges with what the class holds in the field (`held`).
use super::flow::{Flow, Mode, Shared};
use super::{Level, Value};
use crate::engine::source::children;
use crate::java::helpers::{body_children, has_modifier};
use std::collections::HashMap;
use std::rc::Rc;

/// What the class knows of its static fields.
#[derive(Default)]
pub struct Fields {
    /// What a read gives in a method that has not stored the field.
    values: HashMap<String, Value>,
    /// What a read after a store in the same method adds to the stored value.
    held: HashMap<String, Value>,
}

pub fn value(flow: &Flow, class: &str, field: &str) -> Value {
    let known = fields(flow, class);
    known
        .and_then(|fields| fields.values.get(field).copied())
        .unwrap_or(Value::UNKNOWN)
}

/// What FindSecBugs merges into a value the method itself stored in the field. The hardened engine reads the store alone.
pub fn held(flow: &Flow, class: &str, field: &str) -> Value {
    if crate::java::spotbugs::hardened() {
        return Value::SAFE;
    }
    fields(flow, class)
        .and_then(|fields| fields.held.get(field).copied())
        .unwrap_or(Value::SAFE)
}

fn fields(flow: &Flow, class: &str) -> Option<Rc<Fields>> {
    if flow.mode == Mode::Summary || class != flow.own {
        return None;
    }
    let shared = flow.shared;
    let known = shared.statics.borrow().get(class).cloned();
    let fields = match known {
        Some(Some(fields)) => fields,
        Some(None) => return None,
        None => {
            shared.statics.borrow_mut().insert(class.to_string(), None);
            let fields = Rc::new(work(shared, flow.own));
            shared
                .statics
                .borrow_mut()
                .insert(class.to_string(), Some(fields.clone()));
            fields
        }
    };
    Some(fields)
}

fn work<'c>(shared: &Shared<'c, '_>, own: &'c str) -> Fields {
    let context = shared.context;
    let Some(class) = context.classes.get(own) else {
        return Fields::default();
    };
    let mut initial: HashMap<String, Value> = HashMap::new();
    let mut later: HashMap<String, Value> = HashMap::new();
    for member in body_children(*class) {
        match member.kind() {
            "field_declaration" if has_modifier(member, "static") => {
                for declarator in children(member)
                    .into_iter()
                    .filter(|part| part.kind() == "variable_declarator")
                {
                    let (Some(name), Some(given)) = (
                        declarator.child_by_field_name("name"),
                        declarator.child_by_field_name("value"),
                    ) else {
                        continue;
                    };
                    let flow = Flow::new(shared, own, given, None, Mode::Report).run();
                    let held = initial.entry(context.text(name).to_string()).or_default();
                    *held = held.merge(flow.value(given));
                }
            }
            "static_initializer" => {
                for block in children(member).into_iter().filter(|part| part.kind() == "block") {
                    for (name, given) in Flow::new(shared, own, block, None, Mode::Report).run().stores {
                        let held = initial.entry(name).or_default();
                        *held = held.merge(given);
                    }
                }
            }
            "method_declaration" | "constructor_declaration" => {
                let Some(body) = member.child_by_field_name("body") else {
                    continue;
                };
                if !context.text(body).contains('=') {
                    continue;
                }
                let flow = Flow::new(
                    shared,
                    own,
                    body,
                    member.child_by_field_name("parameters"),
                    Mode::Report,
                )
                .run();
                for (name, given) in flow.stores {
                    let held = later.entry(name).or_default();
                    *held = held.merge(given);
                }
            }
            _ => {}
        }
    }
    if crate::java::spotbugs::hardened() {
        later.retain(|name, given| {
            let input = given.level == Level::Tainted;
            if input {
                initial.insert(name.clone(), Value::TAINTED);
            }
            !input
        });
    }
    let mut held = initial.clone();
    for (name, given) in &later {
        if given.level == Level::Tainted {
            held.insert(name.clone(), Value::TAINTED);
        }
    }
    for (name, given) in later {
        initial.entry(name).or_insert(if given.level == Level::Tainted {
            Value::TAINTED
        } else {
            Value::UNKNOWN
        });
    }
    let alone = |fields: HashMap<String, Value>| {
        let kept = fields
            .into_iter()
            .map(|(name, value)| (name, Value { params: 0, ..value }));
        kept.collect()
    };
    Fields {
        values: alone(initial),
        held: alone(held),
    }
}
