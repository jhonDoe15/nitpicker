//! `counted-rows.mts`: every use of a query's result reads how many rows there are, whether there
//! is one, or all rows that the filter finds.
use super::sites::{
    Cap, Subject, called_name, carrier_call, is_counted_source, is_passed_on, is_settled_list, is_wait,
    is_whole_result, mapping_callback, parallel_pattern, then_call,
};
use super::{first_argument, later_references, named};
use crate::typescript::rules::queries::chains::{Step, chain_steps, next_step, outermost_call};
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::security_values::{
    call_name, is_function_node, member_name, static_key, string_value, unwrapped,
};
use crate::typescript::rules::support::nodes::is_assignment_left;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::whole_rows::boolean_uses::is_boolean_use;
use regex::Regex;
use std::sync::LazyLock;

const PIPE: &str = "pipe";
const COUNTS: [&str; 2] = ["length", "rowCount"];
const SINGLE_ROW_STEPS: [&str; 7] = [
    "executeTakeFirst",
    "executeTakeFirstOrThrow",
    "getOne",
    "getOneOrFail",
    "getRawOne",
    "first",
    "get",
];
const SYNCHRONOUS_STEPS: [&str; 2] = ["all", "get"];

static RUNNER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        "^(?:(?:execute|query|run)(?:Raw)?(?:$|All|First|One|Quer|Rows?|Select|SQL|Sql|Statement|Take|With)|takeFirst)",
    )
    .expect("pattern")
});
static SELECT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:select|SELECT)(?-u:\b)").expect("pattern"));
static OFFSET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:offset|OFFSET)(?-u:\b)").expect("pattern"));

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Query,
    Rows,
    Row,
    /// What `Promise.allSettled` gives for the query.
    Settled,
}

#[derive(Clone, Copy)]
struct Held<'s> {
    node: Node<'s>,
    mode: Mode,
    result: Mode,
    /// The list that a single row was taken from.
    rows: Option<Node<'s>>,
}

type Uses<'s> = Option<Vec<Held<'s>>>;

fn identifier_uses<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>, held: Held<'s>) -> Uses<'s> {
    let later = later_references(scopes, identifier);
    if later.is_empty() || later.iter().any(|reference| reference.write) {
        return None;
    }
    Some(
        later
            .into_iter()
            .map(|reference| Held {
                node: reference.identifier,
                ..held
            })
            .collect(),
    )
}

fn joined<'s>(parts: Vec<Uses<'s>>) -> Uses<'s> {
    if parts.is_empty() {
        return None;
    }
    let known: Option<Vec<Vec<Held>>> = parts.into_iter().collect();
    known.map(|known| known.into_iter().flatten().collect())
}

fn field_uses<'s>(scopes: &Scopes<'_, 's>, property: Node<'s>, held: Held<'s>) -> Uses<'s> {
    let key = static_key(property)?;
    if COUNTS.contains(&key.as_str()) {
        return Some(Vec::new());
    }
    let value = property
        .node("value")
        .filter(|value| key == "rows" && value.is("Identifier"))?;
    identifier_uses(scopes, value, held)
}

fn pattern_uses<'s>(scopes: &Scopes<'_, 's>, pattern: Option<Node<'s>>, held: Held<'s>) -> Uses<'s> {
    let pattern = pattern?;
    if pattern.is("Identifier") {
        return identifier_uses(scopes, pattern, held);
    }
    if held.mode != Mode::Rows {
        return None;
    }
    match pattern.kind() {
        "ArrayPattern" => {
            let row = Held {
                mode: Mode::Row,
                rows: Some(outer_of(held.node)),
                ..held
            };
            joined(
                pattern
                    .nodes("elements")
                    .into_iter()
                    .map(|element| {
                        identifier_uses(scopes, Some(element).filter(|element| element.is("Identifier"))?, row)
                    })
                    .collect(),
            )
        }
        "ObjectPattern" => joined(
            pattern
                .nodes("properties")
                .into_iter()
                .map(|property| field_uses(scopes, property, held))
                .collect(),
        ),
        _ => None,
    }
}

fn reads_pairs(name: &str) -> bool {
    name.ends_with("AndCount") || name.ends_with("AndCountAll")
}

fn query_uses<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Uses<'s> {
    let chain = chain_steps(call);
    let steps = chain.steps;
    let end = steps.iter().position(|step| named(step, &["then", PIPE]));
    let before = end.unwrap_or(steps.len()).checked_sub(1).map(|last| &steps[last]);
    let last = match before {
        Some(step) => step.name.clone(),
        None => called_name(chain.root),
    }?;
    if reads_pairs(&last) {
        return None;
    }
    let result = if SINGLE_ROW_STEPS.contains(&last.as_str()) {
        Mode::Row
    } else {
        Mode::Rows
    };
    let mode = if SYNCHRONOUS_STEPS.contains(&last.as_str()) {
        result
    } else {
        Mode::Query
    };
    let held = Held {
        node: call,
        mode,
        result,
        rows: None,
    };
    match end {
        Some(end) => end_uses(scopes, &steps[end], held),
        None => Some(vec![held]),
    }
}

/// `endUses`: what a `then` or `pipe` step does with the rows.
fn end_uses<'s>(scopes: &Scopes<'_, 's>, step: &Step<'s>, held: Held<'s>) -> Uses<'s> {
    let piped = named(step, &[PIPE]);
    if piped && is_passed_on(step.call) {
        return Some(vec![Held {
            node: step.call,
            mode: Mode::Query,
            ..held
        }]);
    }
    let callback = if piped {
        mapping_callback(step.call)
    } else {
        first_argument(step.call)
    };
    let callback = callback.filter(|callback| is_function_node(*callback))?;
    let rows = Held {
        node: callback,
        mode: held.result,
        result: held.result,
        rows: None,
    };
    pattern_uses(scopes, callback.nodes("params").first().copied(), rows)
}

/// `runnerCall`: the function or method that runs the query it gets, by its name.
fn runner_call(site: Node) -> Option<Node> {
    let call = site.parent().filter(|call| call.is("CallExpression"))?;
    call.node("callee").filter(|callee| *callee != site)?;
    call_name(call)
        .is_some_and(|name| RUNNER.is_match(&name))
        .then_some(call)
}

/// `isLengthAssertion`: the list in `expect(rows).toHaveLength(1)`.
fn is_length_assertion(site: Node) -> bool {
    let Some(call) = site
        .parent()
        .filter(|call| call.is("CallExpression") && first_argument(*call) == Some(site))
    else {
        return false;
    };
    call_name(call).as_deref() == Some("expect")
        && next_step(call).and_then(call_name).as_deref() == Some("toHaveLength")
}

fn pending_uses<'s>(scopes: &Scopes<'_, 's>, site: Node<'s>, held: Held<'s>) -> Uses<'s> {
    if is_counted_source(scopes, site) {
        return Some(Vec::new());
    }
    let ready = Held {
        mode: if is_settled_list(site) {
            Mode::Settled
        } else {
            held.result
        },
        ..held
    };
    if let Some(run) = runner_call(site) {
        return Some(vec![Held {
            node: run,
            mode: Mode::Rows,
            result: Mode::Rows,
            rows: None,
        }]);
    }
    match next_step(site) {
        Some(call) => query_uses(scopes, outermost_call(call)),
        None => pattern_uses(scopes, parallel_pattern(scopes, site), ready),
    }
}

fn is_presence_test(node: Node) -> bool {
    let mut site = outer_of(node);
    loop {
        if is_boolean_use(site) {
            return true;
        }
        let Some(parent) = site.parent().filter(|parent| parent.is("LogicalExpression")) else {
            return false;
        };
        let operator = parent.text("operator");
        if operator.as_deref() == Some("??") {
            return false;
        }
        if operator.as_deref() == Some("&&") && parent.node("left") == Some(site) {
            return true;
        }
        site = outer_of(parent);
    }
}

fn is_written(member: Node) -> bool {
    member.parent().is_some_and(|parent| parent.is("UpdateExpression")) || is_assignment_left(member)
}

fn member_uses<'s>(member: Node<'s>, site: Node<'s>, held: Held<'s>) -> Uses<'s> {
    let name = member_name(member);
    let name = name.as_deref();
    if held.mode == Mode::Settled {
        return match name? {
            "value" => Some(vec![Held {
                node: member,
                mode: held.result,
                ..held
            }]),
            "status" | "reason" => Some(Vec::new()),
            _ => None,
        };
    }
    if name.is_some_and(|name| COUNTS.contains(&name)) {
        return (!is_written(member)).then(Vec::new);
    }
    if name == Some("rows") {
        return Some(vec![Held { node: member, ..held }]);
    }
    let element = if name == Some("at") {
        next_step(site)
    } else {
        Some(member).filter(|member| member.flag("computed") && string_value(member.node("property")).is_none())
    };
    element.map(|element| {
        vec![Held {
            node: element,
            mode: Mode::Row,
            rows: Some(site),
            ..held
        }]
    })
}

/// `passedOn`: the value one branch gives, or the promise its callback resolves.
fn passed_on<'s>(scopes: &Scopes<'_, 's>, site: Node<'s>, held: Held<'s>) -> Option<Held<'s>> {
    let parent = site.parent()?;
    let is_choice = (parent.is("ConditionalExpression") && parent.node("test") != Some(site))
        || (parent.is("LogicalExpression") && parent.text("operator").as_deref() != Some("&&"));
    if is_choice {
        return Some(Held { node: parent, ..held });
    }
    let pending = held.mode == Mode::Query;
    let call = carrier_call(scopes, site).or_else(|| then_call(site).filter(|_| !pending))?;
    Some(Held {
        node: call,
        mode: Mode::Query,
        result: if pending { held.result } else { held.mode },
        ..held
    })
}

fn held_uses<'s>(scopes: &Scopes<'_, 's>, held: Held<'s>) -> Uses<'s> {
    let site = outer_of(held.node);
    let parent = site.parent()?;
    if parent.is("VariableDeclarator") && parent.node("init") == Some(site) {
        return pattern_uses(scopes, parent.node("id"), held);
    }
    if is_wait(parent) {
        return Some(vec![Held {
            node: parent,
            mode: held.result,
            ..held
        }]);
    }
    if held.mode != Mode::Query && (is_presence_test(site) || (held.mode == Mode::Rows && is_length_assertion(site))) {
        return Some(Vec::new());
    }
    if let Some(passed) = passed_on(scopes, site, held) {
        return Some(vec![passed]);
    }
    if held.mode == Mode::Query {
        return pending_uses(scopes, site, held);
    }
    let member = Some(parent).filter(|parent| {
        matches!(held.mode, Mode::Rows | Mode::Settled)
            && parent.is("MemberExpression")
            && parent.node("object") == Some(site)
    })?;
    member_uses(member, site, held)
}

/// `isWhole`.
fn is_whole<'s>(scopes: &Scopes<'_, 's>, held: Held<'s>, cap: Option<&Cap>) -> bool {
    let site = outer_of(held.node);
    let checked = cap.filter(|_| !matches!(held.mode, Mode::Query | Mode::Settled));
    checked.is_some_and(|cap| {
        is_whole_result(
            scopes,
            site,
            Subject {
                rows: held.rows.unwrap_or(site),
                cap,
            },
        )
    })
}

fn all_counted<'s>(scopes: &Scopes<'_, 's>, start: Uses<'s>, cap: Option<&Cap>) -> bool {
    let Some(mut pending) = start else { return false };
    while let Some(held) = pending.pop() {
        if is_whole(scopes, held, cap) {
            continue;
        }
        match held_uses(scopes, held) {
            Some(uses) => pending.extend(uses),
            None => return false,
        }
    }
    true
}

/// `readsNoOrder`.
pub fn reads_no_order<'s>(scopes: &Scopes<'_, 's>, query: Node<'s>, limit: Option<Node<'s>>) -> bool {
    let cap = limit.map(|limit| Cap::of(scopes, limit));
    cap.as_ref().is_some_and(Cap::is_none)
        || all_counted(scopes, query_uses(scopes, outermost_call(query)), cap.as_ref())
}

fn running_call(text: Node) -> Option<Node> {
    let call = outer_of(text)
        .parent()
        .filter(|call| call.is("CallExpression") && first_argument(*call).map(unwrapped) == Some(text));
    call.or_else(|| next_step(text))
}

/// `onlyCountedText`: the same for the call that runs an SQL text with one `select` and no offset.
pub fn only_counted_text<'s>(scopes: &Scopes<'_, 's>, text: Node<'s>, source: &str) -> bool {
    if SELECT.find_iter(source).count() != 1 || OFFSET.is_match(source) {
        return false;
    }
    let start = match running_call(text) {
        Some(call) => query_uses(scopes, outermost_call(call)),
        None => Some(vec![Held {
            node: text,
            mode: Mode::Query,
            result: Mode::Rows,
            rows: None,
        }]),
    };
    let cap = Cap::of_text(source, text);
    cap.as_ref().is_some_and(Cap::is_none) || all_counted(scopes, start, cap.as_ref())
}
