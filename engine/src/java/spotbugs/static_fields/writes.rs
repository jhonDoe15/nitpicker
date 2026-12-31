//! ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD: an instance method or constructor writes a static field, also one of
//! another class. Not in a lambda, not for a field with DEBUG in its name or a `boolean` with VERBOSE in it, and not
//! when the field is known to be `null` there (`held`): that is the lazy start of `lazy`.
//!
//! The priority is 1, plus one each for a `private` method, a `synchronized` one or a lock taken before the write, a
//! nested class, a static field read or a static method called before the write, and a public or protected
//! constructor written above the method (or none written in such a class); less one for a public method of a public
//! class. A field known to hold a value counts one less, or one more when `null` is written.
use super::events::{Event, Field};
use super::held::{self, Holds};
use super::{Best, Code, in_interface, nested};
use crate::engine::source::parent;
use crate::java::helpers::has_modifier;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD";
/// Findings of a lower priority are never shown.
const SHOWN: i32 = 2;

/// Whether the name of a field says that it turns extra output on.
fn switch(field: &Field) -> bool {
    field.name.contains("DEBUG") || (field.name.contains("VERBOSE") && matches!(field.kind, Type::Primitive("boolean")))
}

fn open(node: Node) -> bool {
    has_modifier(node, "public") || has_modifier(node, "protected")
}

fn constructor(node: Node) -> bool {
    matches!(
        node.kind(),
        "constructor_declaration" | "compact_constructor_declaration"
    )
}

/// What the class adds to the priority of each of its methods.
struct Class {
    nested: bool,
    public: bool,
    /// Whether javac writes a constructor others may call at the top of the class.
    made: bool,
}

fn check_method(code: &Code, class: &Class, constructed: bool) {
    let member = code.method.member;
    let declared = member.kind().ends_with("_declaration") && member.child_by_field_name("body").is_some();
    let written = |name: &str| declared && !constructor_of_class(member) && has_modifier(member, name);
    let public = written("public") || (in_interface(member) && !written("private"));
    let fixed = 1 + i32::from(written("private")) + i32::from(class.nested) + i32::from(constructed)
        - i32::from(public && class.public);
    let mut locked = code.declares("synchronized");
    let mut shared = false;
    let mut known = None;
    let mut best = Best::default();
    for event in &code.events {
        match event {
            Event::Read(..) | Event::Asserted | Event::Call { is_static: true, .. } => shared = true,
            Event::Enter(_) => locked = true,
            Event::Write(field, at, value) if !switch(field) => {
                let known = known.get_or_insert_with(|| held::before_writes(code));
                let cleared = value.is_some_and(|value| value.kind() == "null_literal");
                let holds = match known.get(&at.id()) {
                    Some(Holds::Null) => continue,
                    Some(Holds::Value) if cleared => 1,
                    Some(Holds::Value) => -1,
                    None => 0,
                };
                let priority = fixed + i32::from(locked) + i32::from(shared) + holds;
                if priority <= SHOWN {
                    best.add(field, priority.max(1) as u8, *at);
                }
            }
            _ => {}
        }
    }
    for (priority, at, field) in best.0.into_values() {
        let message = format!(
            "Write to static field {} from instance method {}",
            code.shown(&field),
            code.method.label
        );
        code.report(PATTERN, at, &field, code.place(&field), (priority, message));
    }
}

/// Whether a member stands for the constructor javac writes, which has no declaration of its own.
fn constructor_of_class(member: Node) -> bool {
    !matches!(member.kind(), "method_declaration") && !constructor(member)
}

pub fn check<'a>(codes: &[Code<'_, 'a>], node: Node<'a>) {
    let Some(first) = codes.first() else { return };
    let member_of_interface = in_interface(node);
    let public = open(node) || member_of_interface;
    let declares = codes.iter().any(|code| constructor(code.method.member));
    let class = Class {
        nested: nested(first.context, first.own),
        public,
        made: !declares && public && node.kind() == "class_declaration",
    };
    let mut constructed = class.made;
    for code in codes.iter().filter(|code| !code.method.lambda) {
        let member = code.method.member;
        if constructor(member) && open(member) && parent(member).is_some() {
            constructed = true;
        }
        if !code.is_static() {
            check_method(code, &class, constructed);
        }
    }
}
