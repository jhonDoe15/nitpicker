//! `guards/known-facts.mts`: the comparisons that hold at a place, from the conditions around it and from the earlier
//! statements that leave or throw otherwise.
use super::statements_before;
use crate::typescript::rules::repeated_work::plain;
use crate::typescript::rules::support::nodes::called_name;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_checks::{is_leaving_call, throwing_names};

const LEAVING: &[&str] = &[
    "BreakStatement",
    "ContinueStatement",
    "ReturnStatement",
    "ThrowStatement",
];
pub const TRUTHY: &str = "truthy";
pub const FALSY: &str = "falsy";

pub struct Fact<'s> {
    pub left: Node<'s>,
    pub operator: String,
    pub right: Option<Node<'s>>,
    /// The node after which nothing may change for the fact to hold.
    pub since: Node<'s>,
}

pub fn leaves(statement: Node) -> bool {
    let last = if statement.is("BlockStatement") {
        statement.nodes("body").last().copied()
    } else {
        Some(statement)
    };
    last.is_some_and(|last| LEAVING.contains(&last.kind()))
}

/// `endsHere`: `leaves`, or a last call that never comes back.
pub fn ends_here(text: &str, branch: Node) -> bool {
    let last = if branch.is("BlockStatement") {
        branch.nodes("body").last().copied()
    } else {
        Some(branch)
    };
    let call = last
        .filter(|last| last.is("ExpressionStatement"))
        .and_then(|last| last.node("expression"));
    leaves(branch)
        || call
            .zip(branch.ancestors().last())
            .is_some_and(|(call, program)| is_leaving_call(call, text, &throwing_names(program)))
}

fn opposite(operator: &str) -> &'static str {
    match operator {
        "===" => "!==",
        "!==" => "===",
        "<" => ">=",
        ">=" => "<",
        ">" => "<=",
        "<=" => ">",
        _ => "",
    }
}

fn fact_of<'s>(test: Node<'s>, holds: bool, since: Node<'s>) -> Option<Fact<'s>> {
    if !test.is("BinaryExpression") {
        return Some(Fact {
            left: test,
            operator: if holds { TRUTHY } else { FALSY }.to_string(),
            right: None,
            since,
        });
    }
    let written = test.text("operator")?;
    let written = if matches!(written.as_ref(), "==" | "!=") {
        format!("{written}=")
    } else {
        written.into_owned()
    };
    let operator = if holds { written } else { opposite(&written).to_string() };
    Some(Fact {
        left: test.node("left")?,
        operator,
        right: test.node("right"),
        since,
    })
}

fn facts_of<'s>(test: Node<'s>, holds: bool, since: Node<'s>, facts: &mut Vec<Fact<'s>>) {
    let test = plain(test);
    let operator = test.text("operator");
    let operator = operator.as_deref().unwrap_or_default();
    match (test.kind(), operator) {
        ("UnaryExpression", "!") => {
            if let Some(inner) = test.node("argument") {
                facts_of(inner, !holds, since, facts);
            }
        }
        ("LogicalExpression", joined) if joined == if holds { "&&" } else { "||" } => {
            for side in ["left", "right"].into_iter().filter_map(|side| test.node(side)) {
                facts_of(side, holds, since, facts);
            }
        }
        _ => facts.extend(fact_of(test, holds, since)),
    }
}

/// `enclosingTest`: the condition a node runs under, and whether it is met there.
fn enclosing_test(node: Node) -> Option<(Node, bool)> {
    let parent = node.parent()?;
    match parent.kind() {
        "IfStatement" | "ConditionalExpression" => {
            let test = parent.node("test").filter(|test| *test != node)?;
            Some((test, parent.node("consequent") == Some(node)))
        }
        "LogicalExpression" if parent.node("right") == Some(node) => {
            let operator = parent.text("operator");
            let holds = operator.as_deref() == Some("&&");
            (operator.as_deref() != Some("??")).then_some((parent.node("left")?, holds))
        }
        _ => None,
    }
}

fn asserted_facts<'s>(statement: Node<'s>, facts: &mut Vec<Fact<'s>>) {
    let Some(call) = statement
        .node("expression")
        .map(plain)
        .filter(|call| call.is("CallExpression"))
    else {
        return;
    };
    let given = call.nodes("arguments");
    let Some(left) = given.first().copied() else { return };
    match called_name(call).as_deref() {
        Some("assert" | "invariant" | "ok") => facts_of(left, true, statement, facts),
        Some("equal" | "strictEqual") => facts.push(Fact {
            left,
            operator: "===".to_string(),
            right: given.get(1).copied(),
            since: statement,
        }),
        _ => {}
    }
}

fn facts_after<'s>(text: &str, statement: Node<'s>, facts: &mut Vec<Fact<'s>>) {
    if statement.is("ExpressionStatement") {
        return asserted_facts(statement, facts);
    }
    let Some(test) = statement.node("test").filter(|_| statement.is("IfStatement")) else {
        return;
    };
    let ends = |branch: &str| statement.node(branch).is_some_and(|branch| ends_here(text, branch));
    if ends("consequent") {
        facts_of(test, false, statement, facts);
    } else if ends("alternate") {
        facts_of(test, true, statement, facts);
    }
}

/// `factsAt`.
pub fn facts_at<'s>(text: &str, at: Node<'s>) -> Vec<Fact<'s>> {
    let mut facts = Vec::new();
    for (test, holds) in std::iter::once(at).chain(at.ancestors()).filter_map(enclosing_test) {
        facts_of(test, holds, test, &mut facts);
    }
    for statement in statements_before(at) {
        facts_after(text, statement, &mut facts);
    }
    facts
}
