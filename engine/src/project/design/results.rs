//! The rules that judge a function by all its callers, and a package by what stands behind its interface. The engine
//! found what they report already; what is left is to say it.
use super::facts::Facts;
use crate::context::calls::callers::repeated::{Repeated, Step};
use crate::context::calls::callers::unread::Unread;
use crate::context::calls::needless::Needless;
use crate::context::calls::unused::Unused;
use crate::context::depth::Depth;
use crate::project::rows::{Anchor, Row};
use crate::typescript::support::numbers::js_number;

pub const SHALLOW: &str = "shallow-module";
pub const UNUSED: &str = "unused-result";
pub const NEEDLESS: &str = "needless-parameter";
pub const STEP: &str = "repeated-caller-step";
pub const UNREAD: &str = "unread-result-field";
const FAILURES: [&str; 5] = ["error", "errors", "failure", "failed", "isError"];

/// The finding about a function, or about a part of it that `symbol` names.
fn row(rule: &str, (file, line): (&str, usize), symbol: &str, message: String) -> Row {
    Row::enforceable(rule, file, format!("{rule}:{file}:{symbol}"), message)
        .symbol(symbol)
        .line(line)
}

/// Pairs a finding on a parameter or field of a function with an old one when only one of the two names changed.
fn member_anchor(file: &str, [name, member, value]: [&str; 3]) -> Anchor {
    let moved = match name {
        "default" => format!("default:{}", file.rsplit('/').next().unwrap_or(file)),
        _ => name.to_string(),
    };
    Anchor {
        key: format!("member:{member}:{value}"),
        other_keys: vec![format!("function:{name}:{value}")],
        move_key: Some(format!("{moved}.{member}:{value}")),
    }
}

fn package_name(name: &str, file: &str) -> String {
    match (name, name.strip_suffix('/')) {
        ("", _) => "The default package".to_string(),
        (_, Some(folder)) => format!("Folder `{folder}`"),
        _ if file.ends_with(".rs") => format!("Module `{name}`"),
        _ => format!("Package `{name}`"),
    }
}

fn shallow(found: &Depth) -> Row {
    let (name, file) = (&found.package, &found.file);
    let body = if file.ends_with(".java") || file.ends_with(".rs") {
        "method"
    } else {
        "function"
    };
    let message = format!(
        "{} is a shallow module: its exported interface has {} members (a cost of {}, one per member plus one per \
         parameter) and only {} statements stand behind it ({} per unit of cost). {} of its {} {body} bodies are one \
         statement or less, and {} hand their parameters on unchanged, so callers learn an interface as large as the \
         code it hides. Merge the layer into the one it forwards to, or move the work its callers do around these \
         calls behind it.",
        package_name(name, file),
        found.interface_members,
        found.interface,
        found.implementation,
        js_number(found.depth),
        found.thin_bodies,
        found.bodies,
        found.pass_throughs,
    );
    let row = Row::enforceable(SHALLOW, file, format!("{SHALLOW}:{name}"), message).line(found.line);
    if name.is_empty() { row } else { row.symbol(name) }
}

pub fn shallow_modules(facts: &Facts) -> Vec<Row> {
    facts.depth.iter().filter(|found| found.shallow).map(shallow).collect()
}

fn unused(found: &Unused) -> Row {
    let name = &found.name;
    let callers = match found.calls {
        1 => "its only call drops it".to_string(),
        calls => format!("all {calls} calls drop it"),
    };
    let advice = match &found.failure {
        Some(failure) => format!(
            "The value has an `{failure}` member, so a failure may be dropped unseen: handle it at the call, or stop \
             returning it."
        ),
        None => "Stop building the value, or make a caller use it.".to_string(),
    };
    let message = format!("`{name}` returns a value and {callers}. {advice}");
    row(UNUSED, (&found.file, found.line), name, message)
}

pub fn unused_results(facts: &Facts) -> Vec<Row> {
    facts.unused.iter().map(unused).collect()
}

fn needless(found: &Needless) -> Row {
    let Needless {
        file,
        line,
        name,
        parameter,
        value,
        calls,
        ..
    } = found;
    let said = match value {
        Some(value) => format!(
            "all {calls} calls pass `{value}`. Remove the parameter and fold the value into the body, which drops the \
             branches no caller reaches."
        ),
        None => {
            format!("none of its {calls} calls pass it. Remove the parameter and keep what the body does without it.")
        }
    };
    let message = format!("`{name}` takes `{parameter}`, but {said}");
    let anchor = member_anchor(file, [name, parameter, value.as_deref().unwrap_or_default()]);
    row(NEEDLESS, (file, *line), &format!("{name}.{parameter}"), message).anchor(anchor)
}

pub fn needless_parameters(facts: &Facts) -> Vec<Row> {
    facts.needless.iter().map(needless).collect()
}

fn step(found: &Repeated) -> Row {
    let (name, calls) = (&found.name, found.calls);
    let said = match &found.step {
        Step::Default { operator, value } => format!(
            "add the same fallback, `{operator} {value}`. Return that value from `{name}`, so that no caller has to \
             know it."
        ),
        Step::Passed { into, file } => format!(
            "only pass its result to `{into}` ({file}). Do that step inside `{name}` and return the finished result, \
             so that no caller can forget it."
        ),
    };
    let message = format!("All {calls} callers of `{name}` {said}");
    row(STEP, (&found.file, found.line), name, message)
}

pub fn repeated_steps(facts: &Facts) -> Vec<Row> {
    facts.steps.iter().map(step).collect()
}

fn unread(found: &Unread) -> impl Iterator<Item = Row> {
    let (file, name) = (&found.file, &found.name);
    let callers = match found.calls {
        1 => "its only caller does not read it".to_string(),
        calls => format!("none of its {calls} callers reads it"),
    };
    found.fields.iter().map(move |field| {
        let advice = if FAILURES.contains(&field.as_str()) {
            format!("Show or handle `{field}` where the result is used, or remove what no caller reads.")
        } else {
            "Remove what no caller reads, with the code that only fills it.".to_string()
        };
        let message = format!("`{name}` returns `{field}`, but {callers}. {advice}");
        row(UNREAD, (file, found.line), &format!("{name}.{field}"), message)
            .anchor(member_anchor(file, [name, field, ""]))
    })
}

pub fn unread_fields(facts: &Facts) -> Vec<Row> {
    facts.unread.iter().flat_map(unread).collect()
}
