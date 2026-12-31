//! What a class does to static fields, measured on test code, each once per method and field, on the line in effect
//! at the write:
//! - `writes`: ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD, an instance method or constructor writes one.
//! - `lazy`: LI_LAZY_INIT_STATIC and LI_LAZY_INIT_UPDATE_STATIC, one filled the first time it is found `null`.
//! - `locks`: SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA, one written under a lock of an instance.
//!
//! `events` lists what a method does to static fields, locks and calls in the order of its instructions, which is
//! how SpotBugs reads it, and `held` follows whether a field is known to hold `null`.
mod always;
mod events;
mod held;
mod lazy;
mod locks;
mod writes;

use super::idioms::{Compiled, compiled};
use super::taint::lines::after;
use super::{Context, names, place};
use crate::engine::source::{ancestor, parent};
use crate::java::helpers::has_modifier;
use events::{Event, Field};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[writes::PATTERN, lazy::PLAIN, lazy::UPDATED, locks::PATTERN];

/// One method with what it does, in the order of its instructions.
struct Code<'m, 'a> {
    context: &'m Context<'a>,
    own: &'m str,
    method: &'m Compiled<'a>,
    events: Vec<Event<'a>>,
}

impl<'a> Code<'_, 'a> {
    fn declares(&self, modifier: &str) -> bool {
        self.method.member.kind().ends_with("_declaration") && has_modifier(self.method.member, modifier)
    }

    /// Whether the class file has the method static: `@UtilityClass` makes every method so.
    fn is_static(&self) -> bool {
        let types = [
            "class_declaration",
            "enum_declaration",
            "record_declaration",
            "object_creation_expression",
        ];
        let class = ancestor(self.method.member, &types);
        let utility = |class| super::lombok::annotated(self.context, class, "UtilityClass");
        self.declares("static") || class.is_some_and(utility)
    }

    fn shown(&self, field: &Field) -> String {
        format!("{}.{}", names::binary(self.context, &field.class), field.name)
    }

    /// The field as SpotBugs places it: by its name in this class, wherever it is declared.
    fn place(&self, field: &Field) -> String {
        place::member(self.context, self.own, &field.name)
    }

    fn report(&self, pattern: &'static str, at: Node<'a>, field: &Field, place: String, found: (u8, String)) {
        let (priority, message) = found;
        if !self.context.wants(&[pattern]) {
            return;
        }
        let shown = self.shown(field);
        self.context.report_listed(
            pattern,
            at,
            after(self.context, at),
            message,
            place,
            priority,
            vec![shown, self.method.label.clone()],
        );
    }
}

/// The best finding of each field: the lowest priority, of equal ones the first.
#[derive(Default)]
struct Best<'a>(BTreeMap<(String, String), (u8, Node<'a>, Field)>);

impl<'a> Best<'a> {
    fn add(&mut self, field: &Field, priority: u8, at: Node<'a>) {
        let key = (field.class.clone(), field.name.clone());
        let better = self.0.get(&key).is_none_or(|(known, ..)| priority < *known);
        if better {
            self.0.insert(key, (priority, at, field.clone()));
        }
    }
}

/// Whether the class is written inside another one, an anonymous class too.
fn nested(context: &Context, own: &str) -> bool {
    names::binary(context, own).contains('$')
}

fn runs_once(method: &Compiled) -> bool {
    method.label.contains("<static initializer for ")
}

/// Whether a member stands in an interface body, where it is public unless it says otherwise.
fn in_interface(node: Node) -> bool {
    parent(node).is_some_and(|body| matches!(body.kind(), "interface_body" | "annotation_type_body"))
}

pub fn static_fields<'a>(context: &Context<'a>, class: Node<'a>) {
    if !context.wants(PATTERNS) {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
        return;
    };
    let methods = compiled(context, &own, class);
    let codes: Vec<Code> = methods
        .iter()
        .filter(|method| !runs_once(method))
        .map(|method| Code {
            context,
            own: &own,
            method,
            events: events::of(context, method),
        })
        .collect();
    if !codes.iter().any(|code| code.events.iter().any(Event::writes)) {
        return;
    }
    writes::check(&codes, class);
    lazy::check(&codes, class);
    for code in &codes {
        locks::check(code);
    }
}
