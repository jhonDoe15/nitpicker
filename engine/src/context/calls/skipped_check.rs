//! `skipped-construction-check`: a constructor stores a parameter only when a condition holds, and another method
//! that something uses stores its parameter in the same field with no check at all.
use crate::context::calls::Function;
use crate::context::state::facts::{Check, How, Leave, Method, Origin, Owner, Value, Write};
use crate::engine::finding::Finding;
use std::collections::HashMap;

pub const RULE: &str = "skipped-construction-check";

const USED_WITHOUT_A_CALLER: &[&str] = &["annotated", "called by a framework or tool"];

/// The name of the parameter or local a write stores as it is.
fn stored(write: &Write) -> Option<&str> {
    match &write.value {
        Value::Derived { from: Origin::Name(name), how: How::Same } => Some(name),
        _ => None,
    }
}

fn about<'a>(write: &'a Write, value: &'a str) -> impl Iterator<Item = &'a Check> {
    let checks = write.checks.iter().chain(&write.later_checks);
    checks.filter(move |check| check.mentions(&write.field) || check.mentions(value))
}

fn null_check(check: &Check) -> bool {
    check.other == Some(Value::Null)
}

fn text(value: &Value) -> Option<&str> {
    match value {
        Value::Derived { from: Origin::Field(name) | Origin::Name(name), .. } => Some(name),
        Value::Literal { text } | Value::Constant { text } | Value::Source { text } => Some(text),
        _ => None,
    }
}

fn condition(check: &Check) -> Option<String> {
    let subject = text(&check.subject)?;
    Some(match (check.operator.as_str(), check.other.as_ref()) {
        (operator, Some(other)) => format!("{subject} {operator} {}", text(other)?),
        (operator, None) => match operator.strip_prefix("not-call:") {
            Some(name) => format!("!{subject}.{name}()"),
            None => format!("{subject}.{}()", operator.strip_prefix("call:")?),
        },
    })
}

/// Whether the constructor rejects values that fail the condition: every path that completes stores the field, and
/// every store holds the condition. A condition that only picks a branch misses one of the two.
fn rejects(owner: &Owner, constructor: usize, field: &str, check: &Check) -> bool {
    let stores = |write: &Write| write.method == constructor && write.field == field;
    let held = |write: &Write| write.checks.contains(check) || write.later_checks.contains(check);
    let mut returns = owner.methods[constructor].groups.iter().filter(|group| group.leave == Leave::Return);
    returns.all(|group| group.writes.iter().any(|at| stores(&owner.writes[*at])))
        && owner.writes.iter().filter(|write| stores(write)).all(held)
}

/// For each field, the conditions a constructor puts on the value it stores there.
fn invariants(owner: &Owner) -> HashMap<&str, String> {
    let mut found = HashMap::new();
    for write in owner.writes.iter().filter(|write| owner.methods[write.method].construction) {
        let Some(value) = stored(write) else { continue };
        let conditions: Vec<String> = about(write, value)
            .filter(|check| !null_check(check) && rejects(owner, write.method, &write.field, check))
            .filter_map(condition)
            .collect();
        if !conditions.is_empty() {
            found.entry(write.field.as_str()).or_insert_with(|| conditions.join(" && "));
        }
    }
    found
}

/// Whether a method other than a constructor tests the field, so the type may check itself again before use.
fn checked_again(owner: &Owner, field: &str) -> bool {
    let writes = owner.writes.iter().filter(|write| !owner.methods[write.method].construction);
    writes.flat_map(|write| write.checks.iter().chain(&write.later_checks)).any(|check| check.mentions(field))
}

/// Annotations stand between the start of a method and its name, so a function is found a few lines below it.
const HEADER_LINES: usize = 30;

/// The functions of the project by file and name.
pub struct Used<'a>(HashMap<(&'a str, &'a str), Vec<&'a Function>>);

impl<'a> Used<'a> {
    pub fn new(functions: &'a [Function]) -> Used<'a> {
        let mut found: HashMap<(&str, &str), Vec<&Function>> = HashMap::new();
        for function in functions {
            let name = function.name.rsplit('.').next().unwrap_or_default();
            found.entry((function.file.as_str(), name)).or_default().push(function);
        }
        Used(found)
    }

    fn holds(&self, file: &str, method: &Method) -> bool {
        let near = |line: usize| line >= method.line && line < method.line + HEADER_LINES;
        let named = self.0.get(&(file, method.name.as_str())).into_iter().flatten();
        named.filter(|function| near(function.line)).min_by_key(|function| function.line).is_some_and(|function| {
            let framework = function.incomplete.as_deref().is_some_and(|why| USED_WITHOUT_A_CALLER.contains(&why));
            framework || function.calls.iter().any(|call| !call.test)
        })
    }
}

pub fn findings(file: &str, owner: &Owner, used: &Used<'_>) -> Vec<Finding> {
    let invariants = invariants(owner);
    let mut found = Vec::new();
    for write in &owner.writes {
        let method = &owner.methods[write.method];
        let Some(condition) = invariants.get(write.field.as_str()) else { continue };
        let Some(value) = stored(write) else { continue };
        let unchecked = !method.construction
            && !method.always_throws
            && !write.other_instance
            && method.calls.is_empty()
            && about(write, value).next().is_none();
        let path = method.file.as_deref().unwrap_or(file);
        if !unchecked || checked_again(owner, &write.field) || !used.holds(path, method) {
            continue;
        }
        let message = format!(
            "{}.{} stores {} without the check a constructor makes: {condition}",
            owner.name, method.name, write.field
        );
        found.push(Finding {
            file: path.into(),
            line: write.line,
            column: 1,
            rule: RULE.to_string(),
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        });
    }
    found
}
