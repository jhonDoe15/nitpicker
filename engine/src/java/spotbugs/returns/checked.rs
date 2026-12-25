//! RV_RETURN_VALUE_IGNORED and RV_EXCEPTION_NOT_THROWN, as MethodReturnCheck reports them in SpotBugs 4.9.8.
//!
//! A dropped call (see `dropped_calls`) is reported:
//! - RV_RETURN_VALUE_IGNORED for a JDK method of `jdk-checked.tsv`, at the priority there, named as there; the table
//!   was measured by calling every public method and constructor of the JDK's `java.*` modules on a value typed as
//!   the class the call is made on, and keeps the rows at priority 1 and 2. A method or constructor marked with an
//!   annotation named `CheckReturnValue`, in any package, is reported at priority 2. A mark on the class, the package
//!   or an overridden method gives priority 3. The lock rows count only when the run names `Lock`.
//! - RV_EXCEPTION_NOT_THROWN for a dropped `new` of a `Throwable`, at priority 1.
//!
//! An exception handler that covers code all on the call's line (see `covered`) adds one to the priority, and one
//! more when the code right after the covered range is on that line too: the next statement of the covered block,
//! the jump past a `try`'s handlers (on the line the `try` statement ends), the copy of a `finally` block (on the
//! line of its first statement); `resourced` judges `synchronized` and `try`-with-resources bodies. Priority 3
//! is not reported. A finding is reported once per method, called method and priority, on the first call's line.
use super::settle::Wait;
use super::{Dropped, covered, jdk, made_on, named};
use crate::engine::finding::Finding;
use crate::engine::source::{children, named_children, parent};
use crate::java::spotbugs::Context;
use crate::java::types::expr::Call;
use crate::java::types::model::flag;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use tree_sitter::Node;

pub const IGNORED: &str = "RV_RETURN_VALUE_IGNORED";
pub const NOT_THROWN: &str = "RV_EXCEPTION_NOT_THROWN";
pub const PATTERNS: &[&str] = &[IGNORED, NOT_THROWN];

type Key = (&'static str, &'static str, &'static str);

/// A row: priority, the name SpotBugs shows, and the JDK class the code of the run must name for SpotBugs to know the
/// mark (a mark it carries over from an interface method).
type Row = (u8, &'static str, Option<&'static str>);

static TABLE: LazyLock<HashMap<Key, Row>> = LazyLock::new(|| {
    let mut table = HashMap::new();
    for line in include_str!("jdk-checked.tsv").lines() {
        let parts: Vec<&'static str> = line.split('\t').collect();
        let [priority, class, method, parameters, shown, rest @ ..] = parts.as_slice() else {
            continue;
        };
        table.insert(
            (*class, *method, *parameters),
            (priority.parse().unwrap_or(3), *shown, rest.first().copied()),
        );
    }
    table
});

/// The row of the JDK method a call runs: looked up on the class the call is made on, or on the declaring class when
/// that is a class of the run.
fn table_row(context: &Context, call: &Call) -> Option<Row> {
    let index = context.resolver.index;
    let on = made_on(context, call);
    let lookup = if index.from_source(&on) { &call.declaring } else { &on };
    let parameters = jdk::parameters(&call.method.parameters);
    if index.from_source(lookup) {
        return None;
    }
    TABLE
        .get(&(lookup.as_str(), call.method.name.as_str(), parameters.as_str()))
        .copied()
}

fn filled(part: &Node) -> bool {
    part.kind() == "finally_clause"
        && part
            .named_child(0)
            .is_some_and(|block| statements(block).next().is_some())
}

fn statements(block: Node) -> impl Iterator<Item = Node> {
    named_children(block)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
}

/// The first statement of a `try` statement's `finally` block with code.
fn finally_start(tried: Node) -> Option<Node> {
    let block = children(tried).into_iter().find(filled)?.named_child(0)?;
    statements(block).next()
}

/// The line the code after a covered block starts on, or `None` when it is on the call's line whatever the source.
fn after_covered(context: &Context, holder: Node) -> Option<usize> {
    match holder.kind() {
        "try_statement" => Some(finally_start(holder).map_or_else(
            || context.line_at(holder.end_byte().saturating_sub(1)),
            |first| context.line(first),
        )),
        "catch_clause" => parent(holder).and_then(finally_start).map(|first| context.line(first)),
        _ => None,
    }
}

/// The `try`-with-resources or `synchronized` statement whose body holds the node with no nearer handler, if any.
fn resources_holder(node: Node) -> Option<Node> {
    let mut inner = node;
    while let Some(holder) = parent(inner) {
        match holder.kind() {
            "try_statement" | "catch_clause" => return None,
            "try_with_resources_statement" | "synchronized_statement" => {
                return holder
                    .child_by_field_name("body")
                    .filter(|body| body.id() == inner.id())
                    .map(|_| holder);
            }
            kind if super::BOUNDARIES.contains(&kind) => return None,
            _ => inner = holder,
        }
    }
    None
}

/// How much the handler that closes resources or exits the monitor adds for a call in the body of a
/// `try`-with-resources or `synchronized` statement: one when every body line past the line of the resources or the
/// lock is the call's line, one more when the body closes on that line. A body all on that line adds two.
fn resourced(context: &Context, node: Node) -> Option<u8> {
    let holder = resources_holder(node)?;
    let body = holder.child_by_field_name("body")?;
    let head = holder
        .child_by_field_name("resources")
        .or_else(|| holder.named_child(0))?;
    let lead = context.line_at(head.end_byte().saturating_sub(1));
    let line = context.line(node);
    let lines: Vec<usize> = statements(body)
        .flat_map(|statement| context.line(statement)..=context.line_at(statement.end_byte().saturating_sub(1)))
        .filter(|at| *at != lead)
        .collect();
    if lines.is_empty() {
        return Some(2);
    }
    let alone = u8::from(lines.iter().all(|at| *at == line));
    Some(alone + u8::from(context.line_at(body.end_byte().saturating_sub(1)) == line))
}

/// How much an exception handler around the call adds to its priority.
fn handled(context: &Context, node: Node) -> u8 {
    if let Some(added) = resourced(context, node) {
        return added;
    }
    if !covered(context, node) {
        return 0;
    }
    let line = context.line(node);
    let mut inner = node;
    while let Some(holder) = parent(inner) {
        let body = holder
            .child_by_field_name("body")
            .filter(|body| body.id() == inner.id());
        let tried = |tried: Node| children(tried).iter().any(filled);
        let ranged = match holder.kind() {
            "try_statement" if tried(holder) || children(holder).iter().any(|part| part.kind() == "catch_clause") => {
                body
            }
            "catch_clause" if parent(holder).is_some_and(tried) => body,
            "synchronized_statement" | "method_declaration" => body,
            "try_with_resources_statement" => Some(inner),
            _ => None,
        };
        if let Some(block) = ranged {
            let next = statements(block)
                .skip_while(|statement| statement.end_byte() <= node.start_byte())
                .nth(1);
            let after = if next.is_some() {
                None
            } else {
                after_covered(context, holder)
            };
            return if after.is_none_or(|after| after == line) { 2 } else { 1 };
        }
        inner = holder;
    }
    1
}

/// The priority SpotBugs gives a call of a method of the run or of a library for its marks: 2 for an annotation
/// named `CheckReturnValue` on the method, 3 for one on its class or package or on a method it overrides, none for
/// a method marked to have its result ignored.
fn marked(context: &Context, call: &Call) -> Option<u8> {
    let index = context.resolver.index;
    let flags = |name: &str| index.get(name).map_or(0, |info| info.flags);
    let parameters = jdk::parameters(&call.method.parameters);
    if call.method.flags & flag::IGNORE_RESULT != 0 {
        return None;
    }
    if call.method.flags & flag::CHECK_RESULT != 0 {
        return Some(2);
    }
    let package = index
        .get(&call.declaring)
        .map(|info| format!("{}.package-info", info.package))
        .unwrap_or_default();
    let overrides = index
        .lineage(&call.declaring)
        .iter()
        .filter(|above| **above != call.declaring)
        .any(|above| {
            index.methods(above, &call.method.name).iter().any(|(_, method)| {
                method.flags & flag::CHECK_RESULT != 0 && jdk::parameters(&method.parameters) == parameters
            })
        });
    ((flags(&call.declaring) | flags(&package)) & flag::CHECK_RESULT != 0 || overrides).then_some(3)
}

/// Whether one of the two patterns takes the call at some priority, reported or not: SpotBugs then does not report
/// it as having no side effect.
pub fn takes(context: &Context, call: &Call) -> bool {
    let index = context.resolver.index;
    (call.method.name == "<init>" && index.is_subtype(&call.declaring, "java.lang.Throwable"))
        || table_row(context, call).is_some()
        || marked(context, call).is_some()
}

/// What a dropped call is: pattern, base priority, message name, place name and the class SpotBugs must read.
type Judged = (&'static str, u8, String, String, Option<&'static str>);

/// How a dropped call is reported, when it is one of the two patterns.
fn judged(context: &Context, dropped: &Dropped, caller: &str) -> Option<Judged> {
    let call = &dropped.call;
    let index = context.resolver.index;
    let from_source = index.from_source(&call.declaring);
    if call.method.name == "<init>" && index.is_subtype(&call.declaring, "java.lang.Throwable") {
        let (full, shown) = named(context, call, &call.declaring, caller, dropped.node);
        let place = if from_source { full } else { shown.clone() };
        return Some((NOT_THROWN, 1, shown, place, None));
    }
    if let Some((priority, shown, needs)) = table_row(context, call) {
        return Some((IGNORED, priority, shown.to_string(), shown.to_string(), needs));
    }
    let priority = marked(context, call)?;
    let (full, shown) = named(context, call, &call.declaring, caller, dropped.node);
    let place = if from_source { full } else { shown.clone() };
    Some((
        IGNORED,
        priority,
        shown,
        place.strip_prefix("java.lang.").map(str::to_string).unwrap_or(place),
        None,
    ))
}

/// Reports the two patterns; a finding SpotBugs makes only when it reads another JDK class waits for the run.
pub fn checked(context: &Context, all: &[Dropped], waiting: &mut Vec<(Wait, Finding)>) {
    if !context.wants(PATTERNS) {
        return;
    }
    let package = context.resolver.scope.package.clone();
    let mut seen = HashSet::new();
    for dropped in all {
        let caller = crate::java::types::scope::enclosing_types(context.resolver.scope, dropped.node)
            .first()
            .map(|own| super::names::binary(context, own))
            .unwrap_or_default();
        let Some((pattern, base, shown, place, needs)) = judged(context, dropped, &caller) else {
            continue;
        };
        let priority = base + handled(context, dropped.node);
        if priority > 2 {
            continue;
        }
        for label in &dropped.labels {
            if !context.wants(&[pattern]) || !seen.insert((pattern, label.clone(), place.clone(), priority)) {
                continue;
            }
            let message = if pattern == NOT_THROWN {
                format!("{shown} not thrown in {label}")
            } else {
                format!("Return value of {shown} ignored in {label}")
            };
            let place = format!("function:{place}|{package}@{shown}");
            let arguments = vec![shown.clone(), label.clone()];
            let Some(finding) = context.finding_listed(pattern, dropped.node, dropped.line, message, place, arguments)
            else {
                continue;
            };
            let finding = Finding {
                priority: Some(priority),
                ..finding
            };
            match needs {
                Some(class) => waiting.push((Wait::Referenced(class.to_string()), finding)),
                None => context.push(finding),
            }
        }
    }
}
