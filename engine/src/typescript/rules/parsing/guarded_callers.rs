//! `guarded-callers.mts`: a parse that a wrapper runs inside its `try`, or in a function of the file that is only
//! called inside one.
use super::wrappers::guards_argument;
use crate::typescript::rules::security_values::{defs, is_function_node, variable_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::path::Path;

fn passed_to_guard(program: Node, file: &Path, run: Node) -> bool {
    let call = run.parent().filter(|call| call.is("CallExpression") && !run.flag("async"));
    let Some(call) = call else { return false };
    let index = call.nodes("arguments").iter().position(|argument| *argument == run);
    let callee = call.node("callee").filter(|callee| callee.is("Identifier")).and_then(|callee| callee.name());
    matches!((index, callee), (Some(index), Some(callee)) if guards_argument(program, file, &callee, index, 0))
}

fn is_caught_call(call: Node, asynchronous: bool) -> bool {
    if asynchronous && !call.parent().is_some_and(|parent| parent.is("AwaitExpression")) {
        return false;
    }
    for ancestor in call.ancestors() {
        if is_function_node(ancestor) {
            return false;
        }
        if ancestor.is("TryStatement") && ancestor.node("handler").is_some() && ancestor.node("block").is_some_and(|block| block.contains(call)) {
            return true;
        }
    }
    false
}

/// The name of a function declared at the top of the file without an export.
fn declared_name(run: Node) -> Option<Node> {
    let top = |node: Node| node.parent().is_some_and(|parent| parent.is("Program"));
    if run.is("FunctionDeclaration") {
        return run.node("id").filter(|_| top(run));
    }
    let declarator = run.parent().filter(|declarator| declarator.is("VariableDeclarator"))?;
    let declaration = declarator.parent().filter(|declaration| declaration.text("kind").as_deref() == Some("const") && top(*declaration))?;
    declarator.node("id").filter(|id| id.is("Identifier") && top(declaration))
}

fn only_called_guarded<'s>(scopes: &Scopes<'_, 's>, run: Node<'s>) -> bool {
    let Some(name) = declared_name(run).filter(|_| !run.flag("generator")) else { return false };
    let Some(symbol) = variable_of(scopes, name) else { return false };
    let declared: Vec<Node> = defs(scopes, name).into_iter().map(|definition| definition.name).collect();
    let uses: Vec<Node> = scopes.references(symbol).into_iter().map(|reference| reference.identifier).filter(|identifier| !declared.contains(identifier)).collect();
    !uses.is_empty()
        && uses.into_iter().all(|used| {
            let call = used.parent().filter(|call| call.is("CallExpression") && call.node("callee") == Some(used));
            call.is_some_and(|call| is_caught_call(call, run.flag("async")))
        })
}

pub fn is_guarded_by_callers<'s>(scopes: &Scopes<'_, 's>, program: Node<'s>, file: &Path, node: Node<'s>) -> bool {
    node.ancestors()
        .find(|ancestor| is_function_node(*ancestor))
        .is_some_and(|run| passed_to_guard(program, file, run) || only_called_guarded(scopes, run))
}
