//! `guard-calls.mts`: a call of a function of this file that throws when the checked argument is outside its
//! base guards the sink as the same `if` written in front of it would.
use super::Scope;
use super::containment::Check;
use super::references::write_count;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

const THROWS: [&str; 1] = ["ThrowStatement"];

fn body_of(node: Node) -> Vec<Node> {
    if node.is("BlockStatement") {
        node.nodes("body")
    } else {
        vec![node]
    }
}

fn cannot_return(statement: Node) -> bool {
    let mut pending = vec![statement];
    while let Some(statement) = pending.pop() {
        if matches!(statement.kind(), "VariableDeclaration" | "ExpressionStatement") {
            continue;
        }
        let branch = statement
            .node("consequent")
            .filter(|_| statement.is("IfStatement") && statement.node("alternate").is_none());
        let Some(mut body) = branch.map(body_of) else {
            return false;
        };
        if !body.pop().is_some_and(|last| last.is("ThrowStatement")) {
            return false;
        }
        pending.extend(body);
    }
    true
}

fn local_function<'s>(scope: &Scope<'_, '_, 's>, callee: Node<'s>) -> Option<Node<'s>> {
    let variable = Some(callee)
        .filter(|callee| callee.is("Identifier"))
        .and_then(|callee| variable_of(scope.scopes, callee))?;
    let mut definitions = scope.scopes.defs(variable);
    let definition = if definitions.len() == 1 {
        definitions.pop()?
    } else {
        return None;
    };
    if write_count(scope.scopes, variable) > usize::from(definition.kind == DefKind::Variable) {
        return None;
    }
    match definition.kind {
        DefKind::FunctionName => Some(definition.node),
        DefKind::Variable => definition
            .node
            .node("init")
            .filter(|value| matches!(value.kind(), "ArrowFunctionExpression" | "FunctionExpression")),
        _ => None,
    }
}

fn throws_when_outside<'s>(scope: &Scope<'_, '_, 's>, helper: Node<'s>, index: usize) -> bool {
    let mut positional = helper
        .list("params")
        .into_iter()
        .filter(|parameter| parameter.is_none_or(|parameter| parameter.name().as_deref() != Some("this")));
    let parameter = positional
        .nth(index)
        .flatten()
        .filter(|parameter| parameter.is("Identifier"));
    let body = helper.node("body").filter(|body| body.is("BlockStatement"));
    let (Some(parameter), Some(body)) = (parameter, body) else {
        return false;
    };
    let Some(variable) =
        variable_of(scope.scopes, parameter).filter(|variable| write_count(scope.scopes, *variable) == 0)
    else {
        return false;
    };
    let check = Check { scope, variable };
    for statement in body.nodes("body") {
        if !cannot_return(statement) {
            return false;
        }
        if check.leaves_when_outside(statement, &THROWS) {
            return true;
        }
    }
    false
}

pub fn calls_throwing_guard<'s>(check: &Check<'_, '_, '_, 's>, statement: Node<'s>) -> bool {
    let Some(expression) = statement
        .node("expression")
        .filter(|_| statement.is("ExpressionStatement"))
    else {
        return false;
    };
    let awaited = expression.is("AwaitExpression");
    let call = if awaited {
        expression.node("argument")
    } else {
        Some(expression)
    };
    let Some(call) = call.filter(|call| call.is("CallExpression") && !call.flag("optional")) else {
        return false;
    };
    let Some(helper) = call
        .node("callee")
        .and_then(|callee| local_function(check.scope, callee))
    else {
        return false;
    };
    if helper.flag("generator") || (helper.flag("async") && !awaited) {
        return false;
    }
    let arguments = call
        .list("arguments")
        .into_iter()
        .map_while(|argument| argument.filter(|argument| !argument.is("SpreadElement")));
    arguments
        .enumerate()
        .any(|(index, argument)| check.is_path_of(argument) && throws_when_outside(check.scope, helper, index))
}
