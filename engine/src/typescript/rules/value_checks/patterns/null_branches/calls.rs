//! `branch-calls/`: calls that leave the branch and calls that only report.
use super::targets::{mentions, target_key};
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const LEAVING_NAMES: [&str; 6] = ["fail", "abort", "die", "panic", "unreachable", "assertNever"];
const LOGGERS: [&str; 8] = ["log", "warn", "info", "error", "debug", "trace", "print", "println"];
const WRITERS: [&str; 9] = [
    "append", "push", "write", "writeln", "add", "set", "send", "emit", "put",
];
const LEAVING_STATEMENTS: [&str; 4] = [
    "ReturnStatement",
    "ThrowStatement",
    "BreakStatement",
    "ContinueStatement",
];

pub fn text_of<'a>(source: &'a str, node: Node) -> &'a str {
    source
        .get(node.start() as usize..node.end() as usize)
        .unwrap_or_default()
}

pub fn callee_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    if callee.is("MemberExpression") && !callee.flag("computed") {
        return callee
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name())
            .map(|name| name.into_owned());
    }
    None
}

fn only_throws(node: Option<Node>) -> bool {
    let Some(node) = node.filter(|node| is_function(*node)) else {
        return false;
    };
    let Some(body) = node.node("body").filter(|body| body.is("BlockStatement")) else {
        return false;
    };
    let statements = body.nodes("body");
    statements.len() == 1 && statements[0].is("ThrowStatement")
}

fn declared_functions(statement: Node) -> Vec<(String, Option<Node>)> {
    let declaration = if statement.is("ExportNamedDeclaration") {
        statement.node("declaration")
    } else {
        Some(statement)
    };
    let Some(declaration) = declaration else {
        return Vec::new();
    };
    if declaration.is("FunctionDeclaration") {
        return declaration
            .node("id")
            .and_then(|id| id.name())
            .map(|name| (name.into_owned(), Some(declaration)))
            .into_iter()
            .collect();
    }
    if !declaration.is("VariableDeclaration") {
        return Vec::new();
    }
    declaration
        .nodes("declarations")
        .into_iter()
        .filter_map(|declarator| {
            let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
            Some((id.name()?.into_owned(), declarator.node("init")))
        })
        .collect()
}

pub fn throwing_names(program: Node) -> HashSet<String> {
    program
        .nodes("body")
        .into_iter()
        .flat_map(declared_functions)
        .filter(|(_, value)| only_throws(*value))
        .map(|(name, _)| name)
        .collect()
}

pub fn is_leaving_call(node: Node, source: &str, throwers: &HashSet<String>) -> bool {
    if !node.is("CallExpression") {
        return false;
    }
    let exits = node
        .node("callee")
        .is_some_and(|callee| matches!(text_of(source, callee), "process.exit" | "process.abort"));
    exits || callee_name(node).is_some_and(|name| LEAVING_NAMES.contains(&name.as_str()) || throwers.contains(&name))
}

fn is_plain_text(node: Node) -> bool {
    node.is("Literal") || (node.is("TemplateLiteral") && node.nodes("expressions").is_empty())
}

fn is_placeholder_call(call: Node) -> bool {
    let Some(name) = callee_name(call) else { return false };
    if LOGGERS.contains(&name.as_str()) {
        return true;
    }
    let arguments = call.nodes("arguments");
    WRITERS.contains(&name.as_str())
        && !arguments.is_empty()
        && arguments.iter().all(|argument| is_plain_text(*argument))
}

fn assigns_key(node: Node, key: &str) -> bool {
    if !node.is("AssignmentExpression") {
        return false;
    }
    let Some(left) = node.node("left") else { return false };
    if left.is("ObjectPattern") || left.is("ArrayPattern") {
        mentions(left, key)
    } else {
        target_key(left).as_deref() == Some(key)
    }
}

pub struct BranchFacts {
    pub acts: bool,
    pub leaves: bool,
    pub initialises: bool,
    pub callees: HashSet<String>,
}

fn acts(branch: Node) -> bool {
    if branch.is("BlockStatement") {
        return branch
            .nodes("body")
            .iter()
            .any(|statement| !statement.is("EmptyStatement"));
    }
    !branch.is("EmptyStatement")
}

pub fn branch_facts(branch: Node, key: &str, source: &str, throwers: &HashSet<String>) -> BranchFacts {
    let nodes = super::targets::nodes_within(branch);
    let stand_ins = nodes.iter().filter(|node| {
        node.is("CallExpression") && !node.nodes("arguments").iter().any(|argument| mentions(*argument, key))
    });
    let callees = stand_ins
        .filter_map(|node| node.node("callee"))
        .map(|callee| text_of(source, callee).to_string())
        .collect();
    BranchFacts {
        acts: acts(branch),
        leaves: nodes.iter().any(|node| {
            LEAVING_STATEMENTS.contains(&node.kind())
                || is_leaving_call(*node, source, throwers)
                || assigns_key(*node, key)
        }),
        initialises: nodes
            .iter()
            .any(|node| node.is("CallExpression") && !is_placeholder_call(*node)),
        callees,
    }
}
