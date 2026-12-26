//! `skipped-construction-check`: a constructor stores a parameter only when a condition holds, and another method
//! that something uses stores its parameter in the same field with no check at all.
use crate::context::calls::Function;
use crate::context::state::facts::{Check, How, Method, Origin, Owner, Value, Write};
use crate::engine::finding::Finding;
use std::collections::HashMap;

pub const RULE: &str = "skipped-construction-check";

const USED_WITHOUT_A_CALLER: &[&str] = &["annotated", "called by a framework or tool"];

/// The name of the parameter or local a write stores as it is.
fn stored(write: &Write) -> Option<&str> {
    match &write.value {
        Value::Derived {
            from: Origin::Name(name),
            how: How::Same,
        } => Some(name),
        _ => None,
    }
}

fn about<'a>(write: &'a Write, value: &'a str) -> impl Iterator<Item = &'a Check> {
    let checks = write.checks.iter().chain(&write.later_checks);
    checks.filter(move |check| check.mentions(&write.field) || check.mentions(value))
}

fn text(value: &Value) -> Option<&str> {
    match value {
        Value::Derived {
            from: Origin::Field(name) | Origin::Name(name),
            how: How::Same,
        } => Some(name),
        Value::Literal { text } | Value::Constant { text } | Value::Source { text } => Some(text),
        _ => None,
    }
}

/// The condition as a message shows it. Null checks and forms that do not render faithfully are left out.
fn condition(check: &Check) -> Option<String> {
    let subject = text(&check.subject)?;
    let operator = check.operator.as_str();
    Some(match check.other.as_ref() {
        Some(other) => match operator.strip_prefix("not-call:").map(|name| ("!", name)) {
            Some((not, name)) => format!("{not}{subject}.{name}({})", text(other)?),
            None => match operator.strip_prefix("call:") {
                Some(name) => format!("{subject}.{name}({})", text(other)?),
                None => format!("{subject} {operator} {}", text(other)?),
            },
        },
        None => match operator.strip_prefix("not-call:") {
            Some(name) => format!("!{subject}.{name}()"),
            None => format!("{subject}.{}()", operator.strip_prefix("call:")?),
        },
    })
}

/// The conditions a constructor holds on every value it stores in the field, when every completing path stores it.
fn rejecting(owner: &Owner, constructor: usize, field: &str) -> Vec<String> {
    let stores: Vec<&Write> = owner
        .writes
        .iter()
        .filter(|write| write.method == constructor && write.field == field)
        .collect();
    let held = |write: &Write, check: &Check| write.checks.contains(check) || write.later_checks.contains(check);
    let Some(first) = stores
        .first()
        .filter(|_| owner.methods[constructor].stored_on_return.contains(field))
    else {
        return Vec::new();
    };
    let Some(value) = stored(first) else { return Vec::new() };
    about(first, value)
        .filter(|check| stores.iter().all(|write| held(write, check)))
        .filter_map(condition)
        .collect()
}

/// For each field, the condition the type puts on it: every constructor that stores it must reject something.
fn invariants(owner: &Owner) -> HashMap<&str, String> {
    let mut found = HashMap::new();
    for field in &owner.fields {
        let name = field.name.as_str();
        let stores = |at: &usize| {
            owner.methods[*at].name == "<init>"
                && owner
                    .writes
                    .iter()
                    .any(|write| write.method == *at && write.field == name)
        };
        let mut conditions = (0..owner.methods.len())
            .filter(stores)
            .map(|at| rejecting(owner, at, name));
        let first = conditions.next().unwrap_or_default();
        if !first.is_empty() && conditions.all(|held| !held.is_empty()) {
            found.insert(name, first.join(" && "));
        }
    }
    found
}

/// Whether a method other than a constructor tests the field, so the type may check itself again before use.
fn checked_again(owner: &Owner, field: &str) -> bool {
    owner
        .methods
        .iter()
        .any(|method| !method.construction && method.tested.iter().any(|name| name == field))
}

/// Annotations stand between the start of a method and its name, so a function is found a few lines below it.
const HEADER_LINES: usize = 30;

fn simple(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// The functions of the project by file and name.
pub struct Used<'a>(HashMap<(&'a str, &'a str), Vec<&'a Function>>);

impl<'a> Used<'a> {
    pub fn new(functions: &'a [Function]) -> Used<'a> {
        let mut found: HashMap<(&str, &str), Vec<&Function>> = HashMap::new();
        for function in functions {
            found
                .entry((function.file.as_str(), simple(&function.name)))
                .or_default()
                .push(function);
        }
        Used(found)
    }

    fn holds(&self, file: &str, method: &Method) -> bool {
        let near = |line: usize| line >= method.line && line < method.line + HEADER_LINES;
        let named = self.0.get(&(file, simple(&method.name))).into_iter().flatten();
        named
            .filter(|function| near(function.line))
            .min_by_key(|function| function.line)
            .is_some_and(|function| {
                let framework = function
                    .incomplete
                    .as_deref()
                    .is_some_and(|why| USED_WITHOUT_A_CALLER.contains(&why));
                framework || function.calls.iter().any(|call| !call.test)
            })
    }
}

pub fn findings(file: &str, owner: &Owner, used: &Used<'_>) -> Vec<Finding> {
    let invariants = invariants(owner);
    let mut found = Vec::new();
    for write in &owner.writes {
        let method = &owner.methods[write.method];
        let Some(condition) = invariants.get(write.field.as_str()) else {
            continue;
        };
        let Some(value) = stored(write) else { continue };
        let unchecked = !method.construction
            && !method.always_throws
            && !write.other_instance
            && method.calls.is_empty()
            && method.plain.iter().any(|name| name == value)
            && about(write, value).next().is_none();
        let path = method.file.as_deref().unwrap_or(file);
        if !unchecked || checked_again(owner, &write.field) || !used.holds(path, method) {
            continue;
        }
        let message = format!(
            "{}.{} stores {} without the check a constructor makes: {condition}",
            owner.name,
            simple(&method.name),
            write.field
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
