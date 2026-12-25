//! `no-stderr-as-failure`: any text on standard error taken as a failed child process. Ported from
//! `no-stderr-as-failure.mts`.
use super::stderr_sources::{Sources, is_stderr_text};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::calls::tracked::{Tracking, tracked};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::{Node, Value};

const RULE: &str = "no-stderr-as-failure";
const NOT_EMPTY: [&str; 3] = ["!==", "!=", ">"];
const MESSAGE: &str = "This treats any text on the standard error of a finished child process as a failure. Standard error also carries warnings, notices and progress: a JVM prints \"Picked up JAVA_TOOL_OPTIONS\" whenever that variable is set, Node.js prints deprecation warnings, package managers print update notices, so the check passes on one machine and fails in a container or CI image. Decide by the exit status (status !== 0, exitCode, the error of the callback) and keep standard error for the message.";

fn is_zero_or_empty(node: Node) -> bool {
    node.is("Literal")
        && match node.get("value") {
            Value::Number(number) => number == 0.0,
            Value::Text(..) => node.text("value").is_some_and(|text| text.is_empty()),
            _ => false,
        }
}

fn length_of(node: Node) -> Option<Node> {
    let named = node.is("MemberExpression")
        && !node.flag("computed")
        && name_of(node.node("property")).as_deref() == Some("length");
    node.node("object").filter(|_| named)
}

fn tested_text(test: Node) -> Option<Node> {
    if test.is("BinaryExpression")
        && test
            .text("operator")
            .is_some_and(|operator| NOT_EMPTY.contains(&operator.as_ref()))
    {
        let right = test.node("right").filter(|right| is_zero_or_empty(*right))?;
        let empty_text = matches!(right.get("value"), Value::Text(..));
        return if empty_text {
            test.node("left")
        } else {
            test.node("left").and_then(length_of)
        };
    }
    length_of(test).or(Some(test))
}

fn is_non_zero_exit(node: Node) -> bool {
    let Some(callee) = node.node("callee") else {
        return false;
    };
    let (owner, property) = if callee.is("MemberExpression") {
        (callee.node("object"), callee.node("property"))
    } else {
        (Some(callee), None)
    };
    let code = node.nodes("arguments").first().copied();
    let non_zero = code.is_some_and(|code| code.is("Literal") && code.get("value") != Value::Number(0.0));
    name_of(owner).as_deref() == Some("process") && name_of(property).as_deref() == Some("exit") && non_zero
}

fn is_reject(callee: Node) -> bool {
    if callee.is("MemberExpression") {
        return name_of(callee.node("object")).as_deref() == Some("Promise")
            && name_of(callee.node("property")).as_deref() == Some("reject");
    }
    name_of(Some(callee)).as_deref() == Some("reject")
}

fn statement_value(node: Node) -> Option<Node> {
    match node.kind() {
        "ExpressionStatement" => node.node("expression"),
        "ReturnStatement" => node.node("argument"),
        _ => Some(node),
    }
}

fn is_failing(node: Node) -> bool {
    if node.is("ThrowStatement") {
        return true;
    }
    let Some(value) = statement_value(node).filter(|value| value.is("CallExpression")) else {
        return false;
    };
    value.node("callee").is_some_and(is_reject) || is_non_zero_exit(value)
}

fn fails(branch: Node) -> bool {
    if branch.is("BlockStatement") {
        branch.nodes("body").into_iter().any(is_failing)
    } else {
        is_failing(branch)
    }
}

fn or_operands(test: Node) -> Vec<Node> {
    let mut operands = vec![test];
    let mut found = Vec::new();
    let mut index = 0;
    while index < operands.len() {
        let operand = operands[index];
        index += 1;
        if operand.is("LogicalExpression") && operand.text("operator").as_deref() == Some("||") {
            operands.extend(operand.node("left").into_iter().chain(operand.node("right")));
        } else {
            found.push(operand);
        }
    }
    found
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    tracked(
        view.program(),
        Tracking::PromisifiedImportsAndAliases,
        |node, bindings| {
            if !(node.is("IfStatement") || node.is("ConditionalExpression"))
                || !node.node("consequent").is_some_and(fails)
            {
                return;
            }
            let sources = Sources { env, bindings };
            for alternative in node.node("test").map(or_operands).unwrap_or_default() {
                if tested_text(alternative).is_some_and(|text| is_stderr_text(sources, text)) {
                    found.push((alternative.start(), alternative.end()));
                }
            }
        },
    );
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
