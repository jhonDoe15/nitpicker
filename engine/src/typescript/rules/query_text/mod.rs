//! `no-malformed-query-text`: query text that is malformed once its literal parts are joined, a comparison with no
//! operand, an INSERT with fewer values than columns, or two fragments that run two words together.
mod text;

use crate::typescript::rules::Context;
use crate::typescript::rules::patterns::syntax::operands_of;
use crate::typescript::rules::secrets::nodes::string_key;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::urls::values::quasi_text;
use text::{OPAQUE, Problem, is_full_query, message, query_text_problem, run_together};

const RULE: &str = "no-malformed-query-text";
const FINAL_PARENTS: [&str; 4] = [
    "ReturnStatement",
    "ArrowFunctionExpression",
    "Property",
    "TaggedTemplateExpression",
];
const QUERY_CALLS: [&str; 18] = [
    "query",
    "execute",
    "run",
    "prepare",
    "all",
    "get",
    "exec",
    "raw",
    "queryRaw",
    "executeRaw",
    "$queryRawUnsafe",
    "$executeRawUnsafe",
    "sql",
    "unsafe",
    "one",
    "many",
    "any",
    "none",
];

fn is_concatenation(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("BinaryExpression") && node.text("operator").as_deref() == Some("+"))
}

fn text_of(node: Node) -> String {
    if let Some(plain) = string_key(node) {
        return plain;
    }
    if node.is("TemplateLiteral") {
        let placeholders = node.nodes("expressions").len();
        let parts = node.nodes("quasis").len();
        return (0..parts)
            .map(|index| {
                format!(
                    "{}{}",
                    quasi_text(node, index),
                    if index < placeholders { OPAQUE } else { "" }
                )
            })
            .collect();
    }
    OPAQUE.to_string()
}

/// The identifier a query text is assigned to, and the statement that holds the assignment.
fn target(node: Node) -> Option<(String, Node)> {
    let parent = node.parent()?;
    let named = |id: Option<Node>| {
        id.filter(|id| id.is("Identifier"))
            .and_then(|id| id.name().map(|name| name.into_owned()))
    };
    if parent.is("VariableDeclarator") {
        return Some((named(parent.node("id"))?, parent.parent()?));
    }
    if parent.is("AssignmentExpression") {
        return Some((named(parent.node("left"))?, parent.parent()?));
    }
    None
}

fn next_statement(statement: Node) -> Option<Node> {
    let parent = statement.parent()?;
    if !(parent.is("BlockStatement") || parent.is("Program")) {
        return None;
    }
    let list = parent.nodes("body");
    // `findIndex` of the ESLint rule gives -1 for a statement that is not listed, which reads the first one.
    let next = list.iter().position(|item| *item == statement).map_or(0, |at| at + 1);
    list.get(next).copied()
}

fn is_query_call(parent: Node) -> bool {
    if !parent.is("CallExpression") {
        return false;
    }
    let Some(callee) = parent.node("callee") else {
        return false;
    };
    let name = if callee.is("MemberExpression") {
        callee
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name().map(|name| name.into_owned()))
    } else if callee.is("Identifier") {
        callee.name().map(|name| name.into_owned())
    } else {
        None
    };
    name.is_some_and(|name| QUERY_CALLS.contains(&name.as_str()))
}

fn is_complete(node: Node, text: &str) -> bool {
    let Some(parent) = node.parent() else { return false };
    if is_query_call(parent) {
        return true;
    }
    if FINAL_PARENTS.contains(&parent.kind()) {
        return is_full_query(text);
    }
    let Some((name, statement)) = target(node) else {
        return false;
    };
    let Some(next) = next_statement(statement) else {
        return false;
    };
    !next
        .descendants()
        .iter()
        .any(|each| each.is("Identifier") && each.name().is_some_and(|found| found == name))
}

fn adjacent_problem(operands: &[Node]) -> Option<Problem> {
    operands.iter().enumerate().find_map(|(index, operand)| {
        let left = string_key(*operand)?;
        let right = string_key(*operands.get(index + 1)?)?;
        run_together(&left, &right)
    })
}

fn check_text(context: &mut Context, node: Node, operands: &[Node], text: String) {
    let complete = is_complete(node, &text);
    if let Some(problem) = query_text_problem(&text, complete).or_else(|| adjacent_problem(operands)) {
        context.report_range(RULE, node.start(), Some(node.end()), message(&problem));
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut found: Vec<(Node, Vec<Node>, String)> = Vec::new();
    for node in view.nodes() {
        let parent_joins = is_concatenation(node.parent());
        match node.kind() {
            "BinaryExpression" if is_concatenation(Some(node)) && !parent_joins => {
                let mut operands = operands_of(node, "+");
                operands.sort_by_key(|operand| operand.start());
                let text = operands.iter().map(|operand| text_of(*operand)).collect();
                found.push((node, operands, text));
            }
            "TemplateLiteral" if !parent_joins => found.push((node, vec![node], text_of(node))),
            "Literal" if !parent_joins && string_key(node).is_some() => found.push((node, vec![node], text_of(node))),
            _ => {}
        }
    }
    for (node, operands, text) in found {
        check_text(context, node, &operands, text);
    }
}
