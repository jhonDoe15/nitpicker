//! `guarding-wrappers.mts`: whether a function runs a callback it is given only inside a `try` that handles it.
use crate::typescript::resolve::{Modules, with_side_parsed};
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::support::view::{Node, View};
use std::path::Path;

const MAX_WRAPPERS: usize = 3;

fn every(root: Node) -> Vec<Node> {
    let mut nodes = vec![root];
    let mut index = 0;
    while index < nodes.len() {
        let children = nodes[index].children();
        nodes.extend(children);
        index += 1;
    }
    nodes
}

fn catches(statement: Node) -> bool {
    statement
        .node("handler")
        .is_some_and(|handler| !every(handler).iter().any(|node| node.is("ThrowStatement")))
}

fn runs_in_try(call: Node, body: Node) -> bool {
    let mut node = call;
    while node != body {
        let Some(parent) = node.parent() else { return false };
        if is_function_node(node) {
            return false;
        }
        if parent.is("TryStatement") && parent.node("block") == Some(node) && catches(parent) {
            return true;
        }
        node = parent;
    }
    false
}

/// The function a top-level declaration of the file gives the name.
fn declared<'v>(program: Node<'v>, name: &str) -> Option<Node<'v>> {
    let named = |node: Option<Node>| node.is_some_and(|id| id.name().as_deref() == Some(name));
    program.nodes("body").into_iter().find_map(|statement| {
        let statement = if statement.is("ExportNamedDeclaration") || statement.is("ExportDefaultDeclaration") {
            statement.node("declaration")?
        } else {
            statement
        };
        if statement.is("FunctionDeclaration") {
            return named(statement.node("id")).then_some(statement);
        }
        if !statement.is("VariableDeclaration") {
            return None;
        }
        let found = statement
            .nodes("declarations")
            .into_iter()
            .find(|declarator| named(declarator.node("id")))?;
        found
            .node("init")
            .filter(|init| init.is("ArrowFunctionExpression") || init.is("FunctionExpression"))
    })
}

/// The exported name and specifier of the import that binds the local name.
fn imported(program: Node, local: &str) -> Option<(String, String)> {
    program
        .nodes("body")
        .into_iter()
        .filter(|statement| statement.is("ImportDeclaration"))
        .find_map(|statement| {
            let specifier = statement.nodes("specifiers").into_iter().find(|specifier| {
                specifier.is("ImportSpecifier")
                    && specifier
                        .node("local")
                        .is_some_and(|id| id.name().as_deref() == Some(local))
            })?;
            let exported = specifier.node("imported")?.name()?.into_owned();
            Some((exported, statement.node("source")?.text("value")?.into_owned()))
        })
}

/// Whether the function named `name` where `program` is written guards the argument at `index`.
pub fn guards_argument(program: Node, file: &Path, name: &str, index: usize, depth: usize) -> bool {
    if depth >= MAX_WRAPPERS {
        return false;
    }
    if let Some(function) = declared(program, name) {
        return guards_parameter(program, file, function, index, depth);
    }
    let Some((exported, specifier)) = imported(program, name) else {
        return false;
    };
    let Some(target) = Modules::shared().followed(&specifier, file) else {
        return false;
    };
    let Ok(text) = crate::engine::encoding::read_typescript(&target) else {
        return false;
    };
    let path = target.to_string_lossy();
    with_side_parsed(&path, &text, |parsed| {
        let view = View::of(parsed.program, parsed.halves);
        let program = view.program();
        declared(program, &exported).is_some_and(|function| guards_parameter(program, &target, function, index, depth))
    })
    .unwrap_or(false)
}

fn guards_parameter(program: Node, file: &Path, function: Node, index: usize, depth: usize) -> bool {
    let parameter = function
        .nodes("params")
        .get(index)
        .copied()
        .filter(|parameter| parameter.is("Identifier"));
    let (Some(name), Some(body)) = (parameter.and_then(|parameter| parameter.name()), function.node("body")) else {
        return false;
    };
    let uses: Vec<Node> = every(body)
        .into_iter()
        .filter(|node| node.is("Identifier") && node.name().as_deref() == Some(name.as_ref()))
        .collect();
    !uses.is_empty()
        && uses.into_iter().all(|used| {
            let Some(call) = used.parent().filter(|call| call.is("CallExpression")) else { return false };
            if call.node("callee") == Some(used) {
                return runs_in_try(call, body);
            }
            let passed = call.nodes("arguments").iter().position(|argument| *argument == used);
            let callee = call.node("callee").filter(|callee| callee.is("Identifier")).and_then(|callee| callee.name());
            matches!((passed, callee), (Some(passed), Some(callee)) if guards_argument(program, file, &callee, passed, depth + 1))
        })
}
