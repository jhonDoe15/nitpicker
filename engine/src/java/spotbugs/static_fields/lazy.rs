//! LI_LAZY_INIT_STATIC and LI_LAZY_INIT_UPDATE_STATIC: a static field tested for `null` (`F == null` or `F != null`,
//! the field first) outside any lock and written after it, with a call, a `new` or a new array between the two. Not
//! for a `String`, a type of the user interface packages, a `synchronized` method or a copy in a local. SpotBugs reads
//! the code top to bottom: a call before a branch does not count inside the branch and counts again after it, and one
//! before a `return`, a `break` or `continue`, or the end of the code the test guards no longer counts. Every way to
//! the write passes the test (`always`). Reported on the line of the test. Hardened, not for a write of `null`, which
//! ends the life of the object (`if (F != null) { F.close(); F = null; }`).
//!
//! It is the second pattern when the field is read again after the write, other than to return it or to test it for
//! `null`: others may see the object before it is filled. The first one is not for a `volatile` field. Priority 2 for
//! the first and 1 for the second, one lower when nothing in the class hints at threads: `synchronized`, a `volatile`
//! field, or a type of `java.util.concurrent` it makes, calls or keeps. The second one is one lower in a private
//! method or a lambda, one lower when nothing was made with `new` or as an array, and one higher for an array and a
//! type of `java.util`.
use super::super::{Context, hardened, names};
use super::always::Ways;
use super::events::{Event, Field, Part};
use super::{Best, Code};
use crate::engine::source::children;
use crate::java::helpers::{class_body, has_modifier};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PLAIN: &str = "LI_LAZY_INIT_STATIC";
pub const UPDATED: &str = "LI_LAZY_INIT_UPDATE_STATIC";
const SHOWN_ON_ONE_THREAD: &[&str] = &["java.awt.", "javax.swing.", "java.applet."];
const CONCURRENT: &str = "java.util.concurrent.";

fn concurrent_type(context: &Context, kind: Option<Type>) -> bool {
    kind.is_some_and(|kind| names::binary(context, &kind.erased().name()).starts_with(CONCURRENT))
}

/// Whether the class itself, not one inside it, hints at several threads.
fn threaded(context: &Context, class: Node) -> bool {
    let Some(body) = class_body(class) else { return false };
    let mut found = false;
    let mut pending = children(body);
    while let Some(node) = pending.pop() {
        found |= match node.kind() {
            "synchronized_statement" => true,
            "method_declaration" => has_modifier(node, "synchronized"),
            "field_declaration" => {
                let kind = node.child_by_field_name("type");
                has_modifier(node, "volatile")
                    || concurrent_type(context, kind.and_then(|kind| context.resolver.type_node(kind)))
            }
            "object_creation_expression" => concurrent_type(context, context.resolver.type_of(node)),
            "method_invocation" => context
                .resolver
                .resolve_call(node)
                .is_some_and(|call| names::binary(context, &call.declaring).starts_with(CONCURRENT)),
            _ => false,
        };
        if found {
            return true;
        }
        if !matches!(
            node.kind(),
            "class_body" | "class_declaration" | "enum_declaration" | "record_declaration"
        ) {
            pending.extend(children(node));
        }
    }
    false
}

#[derive(Clone, Copy, Default)]
struct Calls {
    any: bool,
    made: bool,
}

/// A test for `null` whose field may still be written.
struct Open<'a> {
    field: Field,
    at: Node<'a>,
    ends: Vec<usize>,
    calls: Calls,
    /// The calls made before each piece of code around that may be jumped over. They do not count inside it, and
    /// count again after it.
    before: Vec<(Calls, Part)>,
    written: Option<Node<'a>>,
    over: bool,
    updated: bool,
}

impl Open<'_> {
    fn called(&mut self, made: bool) {
        if self.written.is_none() {
            self.calls.any = true;
            self.calls.made |= made;
        }
    }

    /// Forgets the calls made so far, up to one of the parts around.
    fn forget(&mut self, until: &[Part]) {
        self.calls = Calls::default();
        for (before, part) in self.before.iter_mut().rev() {
            if until.contains(part) {
                break;
            }
            *before = Calls::default();
        }
    }

    fn follow(&mut self, event: &Event) {
        if self.written.is_some() {
            return;
        }
        match event {
            Event::Inside(Part::Endless) => self.before.push((self.calls, Part::Endless)),
            Event::Inside(part) => self.before.push((std::mem::take(&mut self.calls), *part)),
            Event::Outside => {
                if let Some((before, _)) = self.before.pop() {
                    self.calls.any |= before.any;
                    self.calls.made |= before.made;
                }
            }
            Event::Thrown => self.calls = Calls::default(),
            Event::Returned => self.forget(&[Part::Handler]),
            Event::Jumped => self.forget(&[Part::Body, Part::Endless]),
            _ => {}
        }
    }
}

fn watched(field: &Field) -> bool {
    match &field.kind {
        Type::Array(_) => true,
        Type::Class(name, _) => {
            name != "java.lang.String" && !SHOWN_ON_ONE_THREAD.iter().any(|package| name.starts_with(package))
        }
        _ => false,
    }
}

fn found<'a>(code: &Code<'_, 'a>) -> Vec<Open<'a>> {
    let mut open: Vec<Open> = Vec::new();
    let mut held = 0_usize;
    for event in &code.events {
        match event {
            Event::Enter(_) => held += 1,
            Event::Leave => held = held.saturating_sub(1),
            Event::Checked(field, ends, at) => {
                open.retain(|one| one.field != *field || one.written.is_some());
                if held == 0 && watched(field) && !open.iter().any(|one| one.field == *field) {
                    open.push(Open {
                        field: field.clone(),
                        at: *at,
                        ends: ends.clone(),
                        calls: Calls::default(),
                        before: Vec::new(),
                        written: None,
                        over: false,
                        updated: false,
                    });
                }
            }
            Event::Call { makes, .. } => open.iter_mut().for_each(|one| one.called(*makes)),
            Event::Write(field, at, _) => {
                for one in open.iter_mut().filter(|one| one.field == *field) {
                    if one.calls.any && one.written.is_none() {
                        one.written = Some(*at);
                    }
                }
            }
            Event::Read(field, false) => {
                for one in open.iter_mut().filter(|one| one.field == *field) {
                    one.updated |= one.written.is_some() && !one.over;
                }
            }
            Event::Ended(node) => {
                for one in open.iter_mut().filter(|one| one.ends.contains(node)) {
                    if one.written.is_some() {
                        one.over = true;
                    } else {
                        one.calls = Calls::default();
                    }
                }
            }
            other => open.iter_mut().for_each(|one| one.follow(other)),
        }
    }
    open.retain(|one| one.written.is_some());
    open
}

/// Whether the field holds an array or a type of `java.util`, which a second thread finds half filled.
fn collects(field: &Field) -> bool {
    match &field.kind {
        Type::Array(_) => true,
        Type::Class(name, _) => name.starts_with("java.util."),
        _ => false,
    }
}

pub fn check<'a>(codes: &[Code<'_, 'a>], class: Node<'a>) {
    let mut threads = None;
    for code in codes.iter().filter(|code| !code.declares("synchronized")) {
        let (mut plain, mut updated) = (Best::default(), Best::default());
        let emptied = |write: Node| {
            write
                .child_by_field_name("right")
                .is_some_and(|value| unwrap(value).kind() == "null_literal")
        };
        let mut ways = None;
        for one in found(code) {
            let at = one.at;
            let passed = |write| ways.get_or_insert_with(|| Ways::of(code)).pass(at, write);
            if !one.written.is_some_and(passed) || (hardened() && one.written.is_some_and(emptied)) {
                continue;
            }
            let single = !*threads.get_or_insert_with(|| threaded(code.context, class));
            if one.updated {
                let hidden = code.method.lambda || code.declares("private");
                let base = 1 + u8::from(single) + u8::from(hidden) + u8::from(!one.calls.made);
                updated.add(&one.field, (base - u8::from(collects(&one.field))).max(1), at);
            } else if !one.field.volatile {
                plain.add(&one.field, 2 + u8::from(single), at);
            }
        }
        for (pattern, words, best) in [
            (PLAIN, "initialization", plain),
            (UPDATED, "initialization and update", updated),
        ] {
            for (priority, at, field) in best.0.into_values().filter(|(priority, ..)| *priority <= 2) {
                let message = format!(
                    "Incorrect lazy {words} of static field {} in {}",
                    code.shown(&field),
                    code.method.label
                );
                code.report(pattern, at, &field, code.place(&field), (priority, message));
            }
        }
    }
}
