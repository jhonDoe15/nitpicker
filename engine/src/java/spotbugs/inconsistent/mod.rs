//! FindInconsistentSync2's IS2_INCONSISTENT_SYNC: a field the class mostly reads and writes with the object's monitor
//! held, and sometimes without it. Each file notes every access to a field of the run; the run decides once it has
//! seen them all (`settle.rs`).
//!
//! Measured on SpotBugs 4.9.8 (labs in `tests/fixtures/spotbugs/inconsistent_sync*`): only instance fields count
//! that are not `final`, `volatile` or `public`, and not `@GuardedBy` (that is another pattern); a class marked
//! `@NotThreadSafe` is left alone. An access is locked when the monitor of the very object whose field it is is held
//! there (`locks.rs`). Constructors, initializers, private methods only constructors call, anonymous classes and the
//! methods named in `units::SKIPPED` do not count.
mod copies;
mod heap;
mod locks;
mod settle;
mod units;

pub use settle::Sync;

use super::Context;
use super::fields::field_key;
use crate::engine::source::{parent, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::Binding;
use crate::java::types::model::flag;
use tree_sitter::Node;

pub const PATTERN: &str = "IS2_INCONSISTENT_SYNC";

/// One read or write of a field, where SpotBugs meets it; an access javac copies is noted once per copy.
#[derive(Clone)]
pub struct Access {
    pub key: (String, String),
    /// The class whose method makes the access.
    pub class: String,
    /// Where that method comes in the class's table of methods, then the place of the access in it.
    pub order: (u32, usize, usize),
    pub locked: bool,
    /// Locked in the code that makes it, not only by the callers of a private method.
    pub here: bool,
    pub write: bool,
    /// The method makes two heap accesses or more (`heap.rs`).
    pub busy: bool,
    pub file: String,
    pub line: usize,
}

/// What the run needs to know of a field declared in the file.
pub struct Declared {
    pub binary: String,
    /// `@SuppressFBWarnings`, `@GuardedBy` or a `@NotThreadSafe` class keep the pattern off the field.
    pub quiet: bool,
}

/// A field that can take part: an instance field that is not `final` or `public`.
fn candidate(context: &Context, key: &(String, String)) -> bool {
    let Some((_, field)) = context.resolver.index.field(&key.0, &key.1) else {
        return false;
    };
    field.flags & (flag::STATIC | flag::FINAL | flag::PUBLIC) == 0
}

/// Whether a name is the field part of `object.name`, a declared name, or the target of a plain `=`.
fn not_a_read(node: Node) -> bool {
    let Some(holder) = parent(node) else { return true };
    let is = |field: &str| {
        holder
            .child_by_field_name(field)
            .is_some_and(|part| part.id() == node.id())
    };
    match holder.kind() {
        "field_access" => is("field"),
        "method_invocation" | "variable_declarator" => is("name"),
        "assignment_expression" => {
            is("left")
                && holder
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() == "=")
        }
        "parenthesized_expression" => parent(holder).is_some_and(|above| {
            above.kind() == "assignment_expression"
                && above
                    .child_by_field_name("left")
                    .is_some_and(|left| left.id() == holder.id())
                && above
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() == "=")
        }),
        "formal_parameter"
        | "catch_formal_parameter"
        | "labeled_statement"
        | "break_statement"
        | "continue_statement" => true,
        _ => false,
    }
}

/// The field a node reads or writes, as an access: the node itself, whether it is a write, and where it happens.
fn access_of<'a>(context: &Context<'a>, node: Node<'a>) -> Vec<(Node<'a>, bool, usize)> {
    let target = match node.kind() {
        "assignment_expression" => node.child_by_field_name("left"),
        "update_expression" => node.named_child(0),
        _ => None,
    };
    if let Some(target) = target.map(crate::java::types::expr::unwrap) {
        return if matches!(target.kind(), "identifier" | "field_access") {
            vec![(target, true, node.end_byte())]
        } else {
            Vec::new()
        };
    }
    if !matches!(node.kind(), "identifier" | "field_access") || not_a_read(node) {
        return Vec::new();
    }
    if node.kind() == "identifier"
        && !matches!(
            context.resolver.binding(node, context.text(node)),
            Some(Binding::Field(..))
        )
    {
        return Vec::new();
    }
    vec![(node, false, node.start_byte())]
}

/// Notes the fields the file declares and every access the file makes to a field of the run.
pub fn gather<'a>(context: &Context<'a>, sync: &Sync) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    let mut declared = Vec::new();
    let mut accesses = Vec::new();
    let mut units = units::Units::new(context);
    let mut busy = std::collections::HashMap::new();
    walk(context.file.tree.root_node(), |node| {
        if node.kind() == "field_declaration" {
            declared.extend(declarations(context, node));
        }
        for (target, write, at) in access_of(context, node) {
            let Some(key) = field_key(context, target).filter(|key| candidate(context, key)) else {
                continue;
            };
            let (unit, monitors) = units::unit_of(target);
            let Some((class, order)) = units.place(&unit) else {
                continue;
            };
            let held = locks::locked(context, &mut units, &unit, &monitors, target);
            let (locked, here) = (held != locks::Held::No, held == locks::Held::Here);
            let line = super::attributes::line_of(context, target, write);
            let (busy, copies) = match unit {
                units::Unit::Method(code) | units::Unit::Lambda(code) => (
                    *busy.entry(code.id()).or_insert_with(|| heap::busy(context, code)),
                    copies::copies(context, target, code, false),
                ),
                _ => (false, 1),
            };
            let file = context.file.path.clone();
            let access = Access {
                key,
                class,
                order: (order.0, order.1, at),
                locked,
                here,
                write,
                busy,
                file,
                line,
            };
            accesses.extend(std::iter::repeat_n(access, copies));
        }
    });
    sync.note(declared, accesses);
}

/// The fields of a declaration that can take part, with what keeps the pattern off them.
fn declarations(context: &Context, declaration: Node) -> Vec<((String, String), Declared)> {
    if ["static", "final", "public", "volatile"]
        .iter()
        .any(|word| has_modifier(declaration, word))
    {
        return Vec::new();
    }
    let Some(class) = crate::java::types::scope::enclosing_types(context.resolver.scope, declaration)
        .into_iter()
        .next()
    else {
        return Vec::new();
    };
    let guarded = annotated(context, declaration, "GuardedBy");
    let unsafe_class = parent(declaration)
        .and_then(parent)
        .is_some_and(|holder| annotated(context, holder, "NotThreadSafe"));
    let mut found = Vec::new();
    for declarator in crate::java::helpers::declarators(declaration) {
        let Some(name) = declarator.child_by_field_name("name") else {
            continue;
        };
        let name = context.text(name).to_string();
        let suppressed = context
            .finding_listed(PATTERN, declaration, 0, String::new(), String::new(), Vec::new())
            .is_none();
        let binary = format!("{}.{name}", super::names::binary(context, &class));
        found.push((
            (class.clone(), name),
            Declared {
                binary,
                quiet: suppressed || guarded || unsafe_class,
            },
        ));
    }
    found
}

fn annotated(context: &Context, declaration: Node, simple: &str) -> bool {
    let Some(modifiers) = crate::java::helpers::modifiers(declaration) else {
        return false;
    };
    crate::engine::source::children(modifiers)
        .into_iter()
        .any(|annotation| {
            matches!(annotation.kind(), "annotation" | "marker_annotation")
                && annotation
                    .child_by_field_name("name")
                    .is_some_and(|name| context.text(name).rsplit('.').next() == Some(simple))
        })
}
