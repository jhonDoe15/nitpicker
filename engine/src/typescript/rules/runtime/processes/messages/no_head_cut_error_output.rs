//! `no-head-cut-error-output`: only the start of the output of a tool kept in an error. Ported from
//! `no-head-cut-error-output.mts`.
use super::text_base::text_base;
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::references_of;
use crate::typescript::rules::runtime::walk::{name_of, walk};
use crate::typescript::rules::support::view::{Node, Value};

const RULE: &str = "no-head-cut-error-output";
const CUTS: [&str; 3] = ["slice", "substring", "substr"];
const MEASURED_ENDS: [&str; 5] = ["indexOf", "lastIndexOf", "search", "findIndex", "findLastIndex"];
const SHORT_CUT: f64 = 40.0;
const JOINS: [&str; 6] = [
    "TemplateLiteral",
    "BinaryExpression",
    "ConditionalExpression",
    "LogicalExpression",
    "TSAsExpression",
    "ChainExpression",
];
const MESSAGE: &str = "This keeps only the start of the output of a tool and puts it into an error. Build tools, compilers and test runners print the cause at the end (the failing task, the last \"Caused by:\", the summary), so the message keeps the banner and drops the reason. Keep the end (text.slice(-4000)), or the start and the end with a marker between them.";

/// `/^(?:std(?:err|out)|errorOutput)$|(?:Stderr|Stdout|ErrorOutput)$/u`.
fn is_output_name(name: &str) -> bool {
    matches!(name, "stderr" | "stdout" | "errorOutput")
        || ["Stderr", "Stdout", "ErrorOutput"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
}

/// `/(?:^|[a-z])Error$|^(?:reject|fail)$/u`.
fn is_error_callee(name: &str) -> bool {
    if matches!(name, "reject" | "fail") {
        return true;
    }
    name.strip_suffix("Error")
        .is_some_and(|rest| rest.is_empty() || rest.ends_with(|last: char| last.is_ascii_lowercase()))
}

fn is_output_text(node: Node) -> bool {
    let base = text_base(node);
    let name = if base.is("MemberExpression") && !base.flag("computed") {
        name_of(base.node("property"))
    } else {
        name_of(Some(base))
    };
    name.is_some_and(|name| is_output_name(&name))
}

fn callee_name(callee: Node) -> Option<String> {
    if callee.is("MemberExpression") {
        name_of(callee.node("property"))
    } else {
        name_of(Some(callee))
    }
}

fn is_number_below(node: Node, limit: f64) -> bool {
    node.is("Literal") && matches!(node.get("value"), Value::Number(value) if value < limit)
}

fn head_cut(node: Node) -> Option<Node> {
    let callee = node
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let arguments = node.list("arguments");
    let property = name_of(callee.node("property"))?;
    let [Some(start), Some(end)] = arguments.as_slice() else {
        return None;
    };
    let zero = start.is("Literal") && start.get("value") == Value::Number(0.0);
    let measured = end.is("CallExpression")
        && end
            .node("callee")
            .and_then(callee_name)
            .is_some_and(|name| MEASURED_ENDS.contains(&name.as_str()));
    let kept_end = end.is("UnaryExpression") || end.is("SpreadElement") || is_number_below(*end, SHORT_CUT);
    let subtracted = end.is("BinaryExpression") && end.text("operator").as_deref() == Some("-");
    (CUTS.contains(&property.as_str()) && zero && !kept_end && !subtracted && !measured)
        .then(|| callee.node("object"))
        .flatten()
}

fn is_sink(node: Node, value: Node) -> bool {
    if node.is("ThrowStatement") {
        return true;
    }
    if !(node.is("NewExpression") || node.is("CallExpression")) {
        return false;
    }
    let Some(callee) = node.node("callee") else {
        return false;
    };
    let name = callee_name(callee).unwrap_or_default();
    let level = callee.is("MemberExpression") && matches!(name.as_str(), "error" | "fatal");
    node.nodes("arguments").contains(&value) && (is_error_callee(&name) || level)
}

fn sink_step(value: Node) -> Option<Node> {
    let parent = value.parent()?;
    if is_sink(parent, value) {
        return None;
    }
    if parent.is("Property")
        && let Some(object) = parent.parent().filter(|object| object.is("ObjectExpression"))
    {
        return Some(object);
    }
    JOINS.contains(&parent.kind()).then_some(parent)
}

fn sink_of(start: Node) -> Option<Node> {
    let mut last = start;
    while let Some(next) = sink_step(last) {
        last = next;
    }
    last.parent().filter(|parent| is_sink(*parent, last))
}

fn held_sink<'v>(env: Env<'_, '_, 'v>, cut: Node<'v>) -> Option<Node<'v>> {
    let parent = cut.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    let id = parent.node("id").filter(|id| id.is("Identifier"))?;
    let references = references_of(env, id, &id.name()?);
    references
        .into_iter()
        .filter(|reference| reference.read)
        .find_map(|reference| sink_of(reference.identifier))
}

fn keeps_end(scope: Node) -> bool {
    walk(scope, |_| false).into_iter().any(|node| {
        let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
            return false;
        };
        let arguments = node.list("arguments");
        callee_name(callee).is_some_and(|name| CUTS.contains(&name.as_str()))
            && (arguments.len() == 1
                || arguments
                    .first()
                    .copied()
                    .flatten()
                    .is_some_and(|first| first.is("UnaryExpression")))
    })
}

fn enclosing_function(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| {
        matches!(
            ancestor.kind(),
            "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
        )
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let output = head_cut(node).is_some_and(is_output_text);
        let sunk = output && sink_of(node).or_else(|| held_sink(env, node)).is_some();
        if sunk && !keeps_end(enclosing_function(node).unwrap_or(view.program())) {
            found.push((node.start(), node.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
