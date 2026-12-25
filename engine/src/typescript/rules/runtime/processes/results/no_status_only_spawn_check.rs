//! `no-status-only-spawn-check`: a result judged by its exit status alone. Ported from `no-status-only-spawn-check.mts`.
use super::result_fields::{FieldUse, result_field_uses};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::callees::callee_method;
use crate::typescript::rules::runtime::processes::calls::option_lookup::{is_null_literal, literal_option};
use crate::typescript::rules::runtime::processes::calls::tracked::{Tracking, tracked};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::{Node, Value};

const RULE: &str = "no-status-only-spawn-check";
const NUMBER_CHECKS: [&str; 3] = ["isInteger", "isFinite", "isSafeInteger"];
const EXECA_CALLS: [&str; 5] = ["execa", "execaSync", "execaCommand", "execaCommandSync", "execaNode"];
const RELATIONAL: [&str; 4] = ["<", "<=", ">", ">="];
const TEST_PARENTS: [&str; 4] = [
    "IfStatement",
    "ConditionalExpression",
    "WhileStatement",
    "DoWhileStatement",
];
const NODE_CAUSES: [&str; 2] = ["error", "signal"];
const EXECA_CAUSES: [&str; 8] = [
    "failed",
    "signal",
    "timedOut",
    "isTerminated",
    "isCanceled",
    "killed",
    "isForcefullyTerminated",
    "cause",
];
const CASES: &str = "A child that could not start, ran past its timeout, wrote more than maxBuffer or was killed by a signal (the out-of-memory killer included) gives {{status}}: null with error or signal set, and this code reads neither.";
const EXIT_WITH_NULL: &str = "process.exit(null) and process.exitCode = null exit with code 0, so this program reports success for a child that never finished. Handle result.error and result.signal first, then exit with the status (result.status ?? 1).";
const NULL_IN_MESSAGE: &str = "The message then says \"exited with null\" and gives no cause. Handle result.error and result.signal first and put them in the message.";
const NULL_AS_SUCCESS: &str = "This test puts null on the same side as exit code 0, so a child that never finished is taken as a success. Handle result.error and result.signal first, or compare with !== 0 / === 0 so null counts as a failure.";

#[derive(Clone, Copy)]
enum Misuse {
    ExitWithNull,
    NullInMessage,
    NullAsSuccess,
}

struct Shape {
    status: &'static str,
    causes: &'static [&'static str],
}

const NODE_SHAPE: Shape = Shape {
    status: "status",
    causes: &NODE_CAUSES,
};
const EXECA_SHAPE: Shape = Shape {
    status: "exitCode",
    causes: &EXECA_CAUSES,
};

fn shape_of<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, method: &str) -> Option<Shape> {
    if method == "spawnSync" {
        return Some(NODE_SHAPE);
    }
    if !EXECA_CALLS.contains(&method) {
        return None;
    }
    let options = call
        .nodes("arguments")
        .last()
        .copied()
        .filter(|options| options.is("ObjectExpression"))?;
    let rejects =
        literal_option(env, Some(options), "reject").is_some_and(|value| value.get("value") == Value::Bool(false));
    rejects.then_some(EXECA_SHAPE)
}

fn is_process_member(node: Node, name: &str) -> bool {
    node.is("MemberExpression")
        && name_of(node.node("object")).as_deref() == Some("process")
        && name_of(node.node("property")).as_deref() == Some(name)
}

fn is_text_operand(node: Node) -> bool {
    node.is("TemplateLiteral") || (node.is("Literal") && matches!(node.get("value"), Value::Text(..)))
}

fn logical_parent(node: Node) -> Option<Node> {
    node.parent()
        .filter(|parent| parent.is("LogicalExpression") && parent.text("operator").as_deref() != Some("??"))
}

fn is_not(node: Node) -> bool {
    node.is("UnaryExpression") && node.text("operator").as_deref() == Some("!")
}

fn in_test(node: Node) -> bool {
    if node.parent().is_some_and(is_not) {
        return true;
    }
    let mut top = node;
    while let Some(parent) = logical_parent(top) {
        top = parent;
    }
    let Some(parent) = top.parent() else { return false };
    if TEST_PARENTS.contains(&parent.kind()) {
        return parent.node("test") == Some(top);
    }
    is_not(parent)
}

fn misuse(node: Node) -> Option<Misuse> {
    let parent = node.parent()?;
    let exits = parent.is("CallExpression")
        && parent
            .node("callee")
            .is_some_and(|callee| is_process_member(callee, "exit"))
        && parent.nodes("arguments").first() == Some(&node);
    let assigns = parent.is("AssignmentExpression")
        && parent.node("right") == Some(node)
        && parent
            .node("left")
            .is_some_and(|left| is_process_member(left, "exitCode"));
    if exits || assigns {
        return Some(Misuse::ExitWithNull);
    }
    let operator = parent.text("operator");
    let other = if parent.node("left") == Some(node) {
        parent.node("right")
    } else {
        parent.node("left")
    };
    let joined =
        parent.is("BinaryExpression") && operator.as_deref() == Some("+") && other.is_some_and(is_text_operand);
    if parent.is("TemplateLiteral") || joined {
        return Some(Misuse::NullInMessage);
    }
    let relational = parent.is("BinaryExpression")
        && operator
            .as_deref()
            .is_some_and(|operator| RELATIONAL.contains(&operator));
    (relational || in_test(node)).then_some(Misuse::NullAsSuccess)
}

fn is_nothing(node: Node) -> bool {
    is_null_literal(node) || (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
}

fn checks_null(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    match parent.kind() {
        "LogicalExpression" => parent.text("operator").as_deref() == Some("??") && parent.node("left") == Some(node),
        "UnaryExpression" => parent.text("operator").as_deref() == Some("typeof"),
        "CallExpression" if parent.nodes("arguments").first() == Some(&node) => {
            let callee = parent.node("callee");
            let name = match callee.filter(|callee| callee.is("MemberExpression")) {
                Some(member) => name_of(member.node("property")),
                None => name_of(callee),
            };
            name.is_some_and(|name| NUMBER_CHECKS.contains(&name.as_str()))
        }
        "BinaryExpression" => {
            let other = if parent.node("left") == Some(node) {
                parent.node("right")
            } else {
                parent.node("left")
            };
            other.is_some_and(is_nothing)
        }
        _ => false,
    }
}

fn status_misuse<'v>(uses: &[FieldUse<'v>], shape: &Shape) -> Option<(Node<'v>, Misuse)> {
    let statuses: Vec<&FieldUse> = uses.iter().filter(|used| used.field == shape.status).collect();
    if uses.iter().any(|used| shape.causes.contains(&used.field.as_str()))
        || statuses.iter().any(|used| checks_null(used.node))
    {
        return None;
    }
    statuses
        .into_iter()
        .find_map(|used| misuse(used.node).map(|found| (used.node, found)))
}

fn message(found: Misuse, status: &str) -> String {
    let rest = match found {
        Misuse::ExitWithNull => EXIT_WITH_NULL,
        Misuse::NullInMessage => NULL_IN_MESSAGE,
        Misuse::NullAsSuccess => NULL_AS_SUCCESS,
    };
    format!("{CASES} {rest}").replace("{{status}}", status)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    tracked(view.program(), Tracking::PromisifiedImports, |node, bindings| {
        if !node.is("CallExpression") {
            return;
        }
        let Some(method) = node.node("callee").and_then(|callee| callee_method(callee, bindings)) else {
            return;
        };
        let Some(shape) = shape_of(env, node, &method) else {
            return;
        };
        let Some(uses) = result_field_uses(env, node) else {
            return;
        };
        if let Some((used, misuse)) = status_misuse(&uses, &shape) {
            found.push((used.start(), used.end(), message(misuse, shape.status)));
        }
    });
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
