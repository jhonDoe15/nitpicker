//! `arrays/grown-lists.mts`: what `push`, `unshift`, `splice` and a set's `add` put into a list after it was made.
use crate::typescript::rules::queries::chains::next_step;
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::security_values::{defs, is_function_node, member_name, unwrapped};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_checks::fixed_sleep::numbers::constant_number;
use crate::typescript::rules::whole_lists::references_of;
use regex::Regex;
use std::sync::LazyLock;

const GROWING: [&str; 4] = ["add", "push", "splice", "unshift"];
const REMOVED_ONLY: usize = 2;
const REPEATING: [&str; 3] = ["DoWhileStatement", "ForInStatement", "WhileStatement"];
const RISING: [&str; 2] = ["<", "<="];
const FALLING: [&str; 2] = [">", ">="];

static CONSTANT: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)*$").expect("pattern"));

pub struct Growth<'s> {
    pub added: Vec<Node<'s>>,
    pub unlimited: bool,
}

/// `isNamedConstant`: a name like `ROLES` or `roles.ADMIN_ROLES`.
pub fn is_named_constant(node: Node) -> bool {
    let name = if node.is("MemberExpression") {
        member_name(node)
    } else {
        node.name().map(|name| name.into_owned())
    };
    name.is_some_and(|name| CONSTANT.is_match(&name))
}

fn is_fixed_number<'s>(scopes: &Scopes<'_, 's>, node: Option<Node<'s>>) -> bool {
    node.is_some_and(|node| constant_number(scopes, Some(node)).is_some() || is_named_constant(unwrapped(node)))
}

fn conditions_of(test: Option<Node>) -> Vec<Node> {
    let mut conditions: Vec<Node> = test.into_iter().collect();
    let mut at = 0;
    while at < conditions.len() {
        let condition = conditions[at];
        at += 1;
        if condition.is("LogicalExpression") && condition.text("operator").as_deref() == Some("&&") {
            conditions.extend([condition.node("left"), condition.node("right")].into_iter().flatten());
        }
    }
    conditions
}

fn ends_loop<'s>(scopes: &Scopes<'_, 's>, counter: Node<'s>, condition: Node<'s>) -> bool {
    let name = counter.node("id").and_then(|id| id.name());
    let is_counter = |side: Option<Node<'s>>| side.and_then(|side| side.name()) == name;
    let (left, right) = (condition.node("left"), condition.node("right"));
    if !condition.is("BinaryExpression") || !(is_counter(left) || is_counter(right)) {
        return false;
    }
    let (end, rising, falling) = if is_counter(left) {
        (right, RISING, FALLING)
    } else {
        (left, FALLING, RISING)
    };
    let operator = condition.text("operator").unwrap_or_default();
    let ending = rising.contains(&operator.as_ref())
        || (falling.contains(&operator.as_ref()) && is_fixed_number(scopes, counter.node("init")));
    ending && is_fixed_number(scopes, end)
}

/// `isCountedLoop`: a loop whose counter ends at a number or a constant.
fn is_counted_loop<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    let counters = node
        .node("init")
        .filter(|init| init.is("VariableDeclaration"))
        .map(|init| init.nodes("declarations"))
        .unwrap_or_default();
    let conditions = conditions_of(node.node("test"));
    counters.iter().any(|counter| {
        conditions
            .iter()
            .any(|condition| ends_loop(scopes, *counter, *condition))
    })
}

fn repeats<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    if node.is("ForStatement") {
        return !is_counted_loop(scopes, node);
    }
    REPEATING.contains(&node.kind()) || is_function_node(node)
}

fn growth_of<'s>(scopes: &Scopes<'_, 's>, declared: Option<Node<'s>>, identifier: Node<'s>) -> Option<Growth<'s>> {
    let member = outer_of(identifier)
        .parent()
        .filter(|member| member.is("MemberExpression"))?;
    let name = member_name(member).filter(|name| GROWING.contains(&name.as_str()))?;
    let call = next_step(identifier)?;
    let arguments = call.nodes("arguments");
    if name == "splice" && arguments.len() <= REMOVED_ONLY {
        return None;
    }
    let outside: Vec<Node> = declared
        .map(|declared| declared.ancestors().collect())
        .unwrap_or_default();
    let around: Vec<Node> = call
        .ancestors()
        .filter(|ancestor| !outside.contains(ancestor))
        .collect();
    let spreads = arguments
        .into_iter()
        .filter(|argument| argument.is("SpreadElement"))
        .filter_map(|spread| spread.node("argument"));
    let loops = around
        .iter()
        .filter(|ancestor| ancestor.is("ForOfStatement"))
        .filter_map(|found| found.node("right"));
    let unlimited = around.iter().any(|ancestor| repeats(scopes, *ancestor));
    Some(Growth {
        added: spreads.chain(loops).collect(),
        unlimited,
    })
}

/// `growthsOf`.
pub fn growths_of<'s>(scopes: &Scopes<'_, 's>, name: Node<'s>) -> Vec<Growth<'s>> {
    let declared = defs(scopes, name).into_iter().next().map(|definition| definition.name);
    references_of(scopes, name)
        .into_iter()
        .filter_map(|reference| growth_of(scopes, declared, reference.identifier))
        .collect()
}

/// `grownParts`: the lists a growing list gets items from, or `None` when it grows without a limit.
pub fn grown_parts<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Vec<Node<'s>>> {
    let growths = if node.is("Identifier") {
        growths_of(scopes, node)
    } else {
        Vec::new()
    };
    (!growths.iter().any(|growth| growth.unlimited))
        .then(|| growths.into_iter().flat_map(|growth| growth.added).collect())
}
