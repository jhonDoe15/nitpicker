//! `child-steps.mts`: which calls start a child process, directly or through a function of the file.
use super::super::processes::callees::callee_method;
use super::super::processes::resolve::wrapped_expression;
use super::super::walk::walk;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::ModuleBindings;
use std::cell::RefCell;
use std::collections::HashMap;

const STARTS: [&str; 12] = [
    "spawn",
    "spawnSync",
    "execFile",
    "execFileSync",
    "exec",
    "execSync",
    "fork",
    "execa",
    "execaSync",
    "execaNode",
    "execaCommand",
    "execaCommandSync",
];
const WRAPPERS: [&str; 2] = ["AwaitExpression", "TSAsExpression"];

fn starts_child_directly(node: Node, bindings: &ModuleBindings) -> bool {
    if !(node.is("CallExpression") || node.is("NewExpression")) {
        return false;
    }
    node.node("callee")
        .and_then(|callee| callee_method(callee, bindings))
        .is_some_and(|method| STARTS.contains(&method.as_str()))
}

/// `stepCall`: the call a value is, under `await` and `as`.
pub fn step_call(init: Option<Node>) -> Option<Node> {
    let mut value = init?;
    while let Some(inner) = wrapped_expression(value, &WRAPPERS) {
        value = inner;
    }
    value.is("CallExpression").then_some(value)
}

/// `childStarter`: whether a call starts a child, with the answer for each function body remembered.
#[derive(Default)]
pub struct ChildStarter {
    known: RefCell<HashMap<u32, bool>>,
}

impl ChildStarter {
    fn body_starts_child(&self, body: Node, bindings: &ModuleBindings) -> bool {
        if let Some(known) = self.known.borrow().get(&body.index) {
            return *known;
        }
        let starts = walk(body, |_| false)
            .into_iter()
            .any(|node| starts_child_directly(node, bindings));
        self.known.borrow_mut().insert(body.index, starts);
        starts
    }

    pub fn starts_child<'v>(&self, env: Env<'_, '_, 'v>, call: Node<'v>, bindings: &ModuleBindings) -> bool {
        if starts_child_directly(call, bindings) {
            return true;
        }
        let body = env
            .resolve_function(call.node("callee"))
            .and_then(|function| function.node("body"));
        body.is_some_and(|body| self.body_starts_child(body, bindings))
    }
}
