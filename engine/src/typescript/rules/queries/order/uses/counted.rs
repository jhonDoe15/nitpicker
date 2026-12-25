//! `counted-rows.mts`: every use of a query's result reads how many rows there are, whether there
//! is one, or all rows that the filter finds.
use super::sites::{Cap, Subject, is_counted_source, is_whole_result};
use super::{first_argument, later_references, named};
use crate::typescript::rules::queries::chains::{chain_steps, next_step, outermost_call};
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::security_values::{call_name, is_function_node, member_name, static_key, string_value, unwrapped};
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::whole_rows::boolean_uses::is_boolean_use;
use regex::Regex;
use std::sync::LazyLock;

const COUNTS: [&str; 2] = ["length", "rowCount"];
const SINGLE_ROW_STEPS: [&str; 7] = ["executeTakeFirst", "executeTakeFirstOrThrow", "getOne", "getOneOrFail", "getRawOne", "first", "get"];
const SYNCHRONOUS_STEPS: [&str; 2] = ["all", "get"];

static RUNNER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^(?:(?:execute|query|run)(?:Raw)?(?:$|All|First|One|Quer|Rows?|Select|SQL|Sql|Statement|Take|With)|takeFirst)").expect("pattern")
});
static SELECT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:select|SELECT)(?-u:\b)").expect("pattern"));
static LIMIT: LazyLock<Regex> = LazyLock::new(|| {
    let s = r"\t\n\x0B\x0C\r\p{Z}\x{FEFF}";
    Regex::new(&format!("(?i)(?-u:\\b)limit[{s}]+([0-9]+)[{s};]*[`'\"]$")).expect("pattern")
});
static DISTINCT_ON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)distinct[\t\n\x0B\x0C\r\p{Z}\x{FEFF}]+on(?-u:\b)").expect("pattern"));
static OFFSET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:offset|OFFSET)(?-u:\b)").expect("pattern"));

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Query,
    Rows,
    Row,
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
    Some(later.into_iter().map(|reference| Held { node: reference.identifier, ..held }).collect())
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
    let value = property.node("value").filter(|value| key == "rows" && value.is("Identifier"))?;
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
            let row = Held { mode: Mode::Row, rows: Some(outer_of(held.node)), ..held };
            joined(pattern.nodes("elements").into_iter().map(|element| identifier_uses(scopes, Some(element).filter(|element| element.is("Identifier"))?, row)).collect())
        }
        "ObjectPattern" => joined(pattern.nodes("properties").into_iter().map(|property| field_uses(scopes, property, held)).collect()),
        _ => None,
    }
}

fn reads_pairs(name: &str) -> bool {
    name.ends_with("AndCount") || name.ends_with("AndCountAll")
}

fn query_uses<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Uses<'s> {
    let steps = chain_steps(call).steps;
    let then = steps.iter().position(|step| named(step, &["then"]));
    let last = match then {
        Some(then) => steps.get(then.checked_sub(1)?),
        None => steps.last(),
    }?;
    if last.name.as_deref().is_none_or(reads_pairs) {
        return None;
    }
    let result = if named(last, &SINGLE_ROW_STEPS) { Mode::Row } else { Mode::Rows };
    let Some(then) = then else {
        let mode = if named(last, &SYNCHRONOUS_STEPS) { result } else { Mode::Query };
        return Some(vec![Held { node: call, mode, result, rows: None }]);
    };
    let callback = first_argument(steps[then].call).filter(|callback| is_function_node(*callback))?;
    pattern_uses(scopes, callback.nodes("params").first().copied(), Held { node: callback, mode: result, result, rows: None })
}

/// `parallelPattern`: the name that `const [a, b] = await Promise.all([...])` gives the query.
fn parallel_pattern(site: Node) -> Option<Node> {
    let list = site.parent().filter(|list| list.is("ArrayExpression"))?;
    let call = list.parent().filter(|call| call.is("CallExpression"))?;
    let callee = call.node("callee").map(unwrapped).filter(|callee| callee.is("MemberExpression"))?;
    let parallel = is_identifier(callee.node("object").map(unwrapped), "Promise") && member_name(callee).as_deref() == Some("all");
    let awaited = call.parent().filter(|awaited| parallel && awaited.is("AwaitExpression"))?;
    let declarator = outer_of(awaited).parent().filter(|declarator| declarator.is("VariableDeclarator"))?;
    let pattern = declarator.node("id").filter(|id| id.is("ArrayPattern"))?;
    let index = list.list("elements").iter().position(|element| *element == Some(site))?;
    pattern.list("elements").get(index).copied().flatten()
}

/// `runnerCall`: the function or method that runs the query it gets, by its name.
fn runner_call(site: Node) -> Option<Node> {
    let call = site.parent().filter(|call| call.is("CallExpression"))?;
    call.node("callee").filter(|callee| *callee != site)?;
    call_name(call).is_some_and(|name| RUNNER.is_match(&name)).then_some(call)
}

/// `isLengthAssertion`: the list in `expect(rows).toHaveLength(1)`.
fn is_length_assertion(site: Node) -> bool {
    let Some(call) = site.parent().filter(|call| call.is("CallExpression") && first_argument(*call) == Some(site)) else { return false };
    call_name(call).as_deref() == Some("expect") && next_step(call).and_then(call_name).as_deref() == Some("toHaveLength")
}

fn pending_uses<'s>(scopes: &Scopes<'_, 's>, site: Node<'s>, held: Held<'s>) -> Uses<'s> {
    if is_counted_source(scopes, site) {
        return Some(Vec::new());
    }
    let ready = Held { mode: held.result, ..held };
    if let Some(run) = runner_call(site) {
        return Some(vec![Held { node: run, mode: Mode::Rows, result: Mode::Rows, rows: None }]);
    }
    match next_step(site) {
        Some(call) => query_uses(scopes, outermost_call(call)),
        None => pattern_uses(scopes, parallel_pattern(site), ready),
    }
}

fn is_presence_test(node: Node) -> bool {
    let mut site = outer_of(node);
    loop {
        if is_boolean_use(site) {
            return true;
        }
        let Some(parent) = site.parent().filter(|parent| parent.is("LogicalExpression")) else { return false };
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
    member.parent().is_some_and(|parent| parent.is("UpdateExpression") || (parent.is("AssignmentExpression") && parent.node("left") == Some(member)))
}

fn member_uses<'s>(member: Node<'s>, site: Node<'s>, held: Held<'s>) -> Uses<'s> {
    let name = member_name(member);
    let name = name.as_deref();
    if name.is_some_and(|name| COUNTS.contains(&name)) {
        return (!is_written(member)).then(Vec::new);
    }
    if name == Some("rows") {
        return Some(vec![Held { node: member, ..held }]);
    }
    let element = if name == Some("at") { next_step(site) } else { Some(member).filter(|member| member.flag("computed") && string_value(member.node("property")).is_none()) };
    element.map(|element| vec![Held { node: element, mode: Mode::Row, rows: Some(site), ..held }])
}

/// `thenCall`: the `then` call that gives on what its callback returns.
fn then_call(site: Node) -> Option<Node> {
    let parent = site.parent()?;
    let callback = if parent.is("ReturnStatement") { parent.ancestors().find(|ancestor| is_function_node(*ancestor))? } else { parent };
    let call = callback.parent().filter(|call| is_function_node(callback) && call.is("CallExpression"))?;
    let gives_on = first_argument(call) == Some(callback) && call_name(call).as_deref() == Some("then") && next_step(call).is_none();
    gives_on.then_some(call)
}

/// `passedOn`: the value one branch gives, or the promise its callback resolves.
fn passed_on<'s>(site: Node<'s>, held: Held<'s>) -> Option<Held<'s>> {
    let parent = site.parent()?;
    let is_choice = (parent.is("ConditionalExpression") && parent.node("test") != Some(site))
        || (parent.is("LogicalExpression") && parent.text("operator").as_deref() != Some("&&"));
    if is_choice {
        return Some(Held { node: parent, ..held });
    }
    let call = then_call(site).filter(|_| held.mode != Mode::Query)?;
    Some(Held { node: call, mode: Mode::Query, result: held.mode, ..held })
}

fn held_uses<'s>(scopes: &Scopes<'_, 's>, held: Held<'s>) -> Uses<'s> {
    let site = outer_of(held.node);
    let parent = site.parent()?;
    if parent.is("VariableDeclarator") && parent.node("init") == Some(site) {
        return pattern_uses(scopes, parent.node("id"), held);
    }
    if parent.is("AwaitExpression") {
        return Some(vec![Held { node: parent, mode: held.result, ..held }]);
    }
    if held.mode != Mode::Query && (is_presence_test(site) || (held.mode == Mode::Rows && is_length_assertion(site))) {
        return Some(Vec::new());
    }
    if let Some(passed) = passed_on(site, held) {
        return Some(vec![passed]);
    }
    if held.mode == Mode::Query {
        return pending_uses(scopes, site, held);
    }
    let member = Some(parent).filter(|parent| held.mode == Mode::Rows && parent.is("MemberExpression") && parent.node("object") == Some(site))?;
    member_uses(member, site, held)
}

/// `isWhole`.
fn is_whole<'s>(scopes: &Scopes<'_, 's>, held: Held<'s>, cap: Option<&Cap>) -> bool {
    let site = outer_of(held.node);
    let checked = cap.filter(|_| held.mode != Mode::Query);
    checked.is_some_and(|cap| is_whole_result(scopes, site, Subject { rows: held.rows.unwrap_or(site), cap }))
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
    cap.as_ref().is_some_and(Cap::is_none) || all_counted(scopes, query_uses(scopes, outermost_call(query)), cap.as_ref())
}

fn running_call(text: Node) -> Option<Node> {
    let call = outer_of(text).parent().filter(|call| call.is("CallExpression") && first_argument(*call).map(unwrapped) == Some(text));
    call.or_else(|| next_step(text))
}

/// `onlyCountedText`: the same for the call that runs an SQL text with one `select` and no offset.
pub fn only_counted_text<'s>(scopes: &Scopes<'_, 's>, text: Node<'s>, source: &str) -> bool {
    if SELECT.find_iter(source).count() != 1 || OFFSET.is_match(source) {
        return false;
    }
    let start = match running_call(text) {
        Some(call) => query_uses(scopes, outermost_call(call)),
        None => Some(vec![Held { node: text, mode: Mode::Query, result: Mode::Rows, rows: None }]),
    };
    let size = LIMIT.captures(source).filter(|_| !DISTINCT_ON.is_match(source)).and_then(|found| found[1].parse::<f64>().ok());
    let cap = size.map(|size| Cap::written(size, text));
    cap.as_ref().is_some_and(Cap::is_none) || all_counted(scopes, start, cap.as_ref())
}
