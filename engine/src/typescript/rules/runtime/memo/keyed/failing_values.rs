//! Ported from `keyed/failing-values.mts`: whether a stored value is a promise that can reject.
use super::makers::{NESTED, own_nodes, returned_from, static_method};
use crate::typescript::rules::lifecycles::close_scopes::function_name;
use crate::typescript::rules::promises::callees::cannot_reject;
use crate::typescript::rules::runtime::lifecycles::scopes::source_of;
use crate::typescript::rules::support::nodes::{is_function, name_of, unwrap_expression};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::type_flags;
use regex::Regex;
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::LazyLock;

static WEB_CRYPTO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bsubtle(?:\(\))?$").expect("pattern"));
const HOLDING: [&str; 4] = ["all", "race", "any", "try"];

pub struct Failures<'c, 'a, 'v> {
    source: &'c str,
    scopes: &'c Scopes<'a, 'v>,
    types: &'c RefCell<Types>,
    map: &'c str,
    seen: HashSet<u32>,
}

fn assigned_value(name: Node) -> Option<Node> {
    let parent = name.parent()?;
    match parent.kind() {
        "VariableDeclarator" if parent.node("id") == Some(name) => parent.node("init"),
        "AssignmentExpression" if parent.node("left") == Some(name) => parent.node("right"),
        _ => None,
    }
}

fn member_function(call: Node) -> Option<Node> {
    let (name, receiver) = static_method(call)?;
    let body = call
        .ancestors()
        .find(|ancestor| ancestor.is("ClassBody"))
        .filter(|_| receiver.is("ThisExpression"))?;
    let values = body.nodes("body").into_iter().filter_map(|member| member.node("value"));
    values
        .filter(|value| is_function(*value))
        .find(|function| function_name(*function).as_deref() == Some(name.as_str()))
}

fn unguarded_nodes(root: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        found.push(node);
        if node == root || !NESTED.contains(&node.kind()) {
            let guarded = node
                .node("block")
                .filter(|_| node.is("TryStatement") && node.node("handler").is_some());
            pending.extend(node.children().into_iter().filter(|child| Some(*child) != guarded));
        }
    }
    found
}

fn rejects_by_hand(node: Node) -> bool {
    node.is("ThrowStatement")
        || static_method(node)
            .is_some_and(|(name, receiver)| name == "reject" && name_of(Some(receiver)).as_deref() == Some("Promise"))
}

fn rethrows(handler: Option<Node>) -> bool {
    let body = handler
        .filter(|handler| is_function(*handler))
        .and_then(|handler| handler.node("body"));
    body.is_some_and(|body| own_nodes(body).into_iter().any(rejects_by_hand))
}

fn reads_default_export(handler: Option<Node>) -> bool {
    let body = handler
        .filter(|handler| handler.is("ArrowFunctionExpression"))
        .and_then(|handler| handler.node("body"));
    body.filter(|body| body.is("MemberExpression"))
        .is_some_and(|body| name_of(body.node("property")).as_deref() == Some("default"))
}

fn executor_can_reject(made: Node) -> bool {
    let executor = made
        .nodes("arguments")
        .first()
        .copied()
        .filter(|executor| is_function(*executor));
    name_of(made.node("callee")).as_deref() == Some("Promise")
        && executor.is_some_and(|executor| executor.nodes("params").len() > 1)
}

impl<'c, 'a, 'v> Failures<'c, 'a, 'v> {
    pub fn new(source: &'c str, scopes: &'c Scopes<'a, 'v>, types: &'c RefCell<Types>, map: &'c str) -> Self {
        Failures {
            source,
            scopes,
            types,
            map,
            seen: HashSet::new(),
        }
    }

    fn is_stored_read(&self, value: Node) -> bool {
        static_method(unwrap_expression(value)).is_some_and(|(name, receiver)| {
            name == "get" && source_of(self.source, unwrap_expression(receiver)) == self.map
        })
    }

    fn attempts(&self, name: Node<'v>) -> Vec<Node<'v>> {
        let Some(variable) = self.scopes.variable_named(name) else {
            return Vec::new();
        };
        let written = self
            .scopes
            .references(variable)
            .into_iter()
            .filter_map(|reference| assigned_value(reference.identifier));
        written.filter(|value| !self.is_stored_read(*value)).collect()
    }

    fn is_thenable(&self, node: Node) -> bool {
        let mut types = self.types.borrow_mut();
        let handle = types.handle_at(None, node.start(), node.end());
        handle.is_some_and(|handle| types.is_thenable_at(&handle))
    }

    fn may_be_promise(&self, node: Node) -> bool {
        let mut types = self.types.borrow_mut();
        let Some(handle) = types.handle_at(None, node.start(), node.end()) else {
            return true;
        };
        let Some(kind) = types.type_at_handle(&handle) else {
            return true;
        };
        let open = types
            .parts(&kind)
            .iter()
            .any(|part| part.flags & (type_flags::ANY_OR_UNKNOWN | type_flags::INSTANTIABLE) != 0);
        open || types.is_thenable_at(&handle)
    }

    fn awaited_can_reject(&mut self, value: Node<'v>) -> bool {
        self.may_be_promise(value) && self.can_reject(value, true)
    }

    pub fn holds_promise(&self, value: Node<'v>) -> bool {
        let stored = unwrap_expression(value);
        let attempts = if stored.is("Identifier") {
            self.attempts(stored)
        } else {
            Vec::new()
        };
        std::iter::once(value)
            .chain(attempts)
            .any(|node| self.is_thenable(node))
    }

    fn named_function(&self, callee: Node<'v>) -> Option<Node<'v>> {
        let definition = self
            .scopes
            .defs(self.scopes.variable_named(callee)?)
            .into_iter()
            .next()?;
        if definition.kind == DefKind::FunctionName && is_function(definition.node) {
            return Some(definition.node);
        }
        let constant = definition.kind == DefKind::Variable
            && definition
                .node
                .parent()
                .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
        definition
            .node
            .node("init")
            .filter(|init| constant && is_function(*init))
    }

    fn called_function(&self, call: Node<'v>) -> Option<Node<'v>> {
        let callee = unwrap_expression(call.node("callee")?);
        if is_function(callee) {
            return Some(callee);
        }
        if callee.is("Identifier") {
            self.named_function(callee)
        } else {
            member_function(call)
        }
    }

    fn function_can_fail(&mut self, function: Node<'v>) -> bool {
        let Some(body) = function.node("body").filter(|_| self.seen.insert(function.index)) else {
            return false;
        };
        let open = unguarded_nodes(body);
        let fails = open.iter().any(|node| match node.kind() {
            "ThrowStatement" => true,
            "ForOfStatement" => node.flag("await"),
            "AwaitExpression" => node
                .node("argument")
                .is_some_and(|argument| self.awaited_can_reject(argument)),
            _ => false,
        });
        fails
            || returned_from(function)
                .into_iter()
                .any(|value| open.contains(&value) && self.is_thenable(value) && self.can_reject(value, false))
    }

    fn together_can_reject(&mut self, list: Option<Node<'v>>) -> bool {
        let Some(list) = list.filter(|list| list.is("ArrayExpression")) else {
            return true;
        };
        list.nodes("elements")
            .into_iter()
            .any(|element| self.awaited_can_reject(element))
    }

    fn chained_can_reject(&mut self, call: Node<'v>, unknown: bool) -> Option<bool> {
        let (name, receiver) = static_method(call)?;
        let arguments = call.nodes("arguments");
        let (first, second) = (arguments.first().copied(), arguments.get(1).copied());
        if WEB_CRYPTO.is_match(source_of(self.source, receiver)) || (name == "then" && reads_default_export(first)) {
            return Some(false);
        }
        match name.as_str() {
            "catch" => Some(rethrows(first) && self.can_reject(receiver, unknown)),
            "then" if second.is_some() => Some(rethrows(second) && self.can_reject(receiver, unknown)),
            "then" => {
                let next = first.filter(|next| is_function(*next));
                Some(self.can_reject(receiver, unknown) || next.is_some_and(|next| self.function_can_fail(next)))
            }
            "finally" => Some(self.can_reject(receiver, unknown)),
            _ => (name_of(Some(receiver)).as_deref() == Some("Promise"))
                .then(|| HOLDING.contains(&name.as_str()) && self.together_can_reject(first)),
        }
    }

    fn call_can_reject(&mut self, call: Node<'v>, unknown: bool) -> bool {
        if let Some(known) = self.chained_can_reject(call, unknown) {
            return known;
        }
        if let Some(function) = self.called_function(call) {
            return self.function_can_fail(function);
        }
        let Some(callee) = call.node("callee") else {
            return true;
        };
        let mut types = self.types.borrow_mut();
        let handle = types.handle_at(None, callee.start(), callee.end());
        !handle.is_some_and(|handle| cannot_reject(&mut types, &handle))
    }

    fn name_can_reject(&mut self, name: Node<'v>, unknown: bool) -> bool {
        let attempts = self.attempts(name);
        if attempts.is_empty() {
            return unknown;
        }
        let values: Vec<Node> = attempts
            .into_iter()
            .filter(|value| !self.seen.contains(&value.index))
            .collect();
        self.seen.extend(values.iter().map(|value| value.index));
        values.into_iter().any(|value| self.can_reject(value, false))
    }

    fn can_reject(&mut self, written: Node<'v>, unknown: bool) -> bool {
        let value = unwrap_expression(written);
        let mut either = |first: &str, second: &str| {
            [first, second]
                .into_iter()
                .filter_map(|key| value.node(key))
                .any(|part| self.can_reject(part, unknown))
        };
        match value.kind() {
            "LogicalExpression" => either("left", "right"),
            "ConditionalExpression" => either("consequent", "alternate"),
            "CallExpression" => self.call_can_reject(value, unknown),
            "ImportExpression" => false,
            "NewExpression" => executor_can_reject(value),
            "Identifier" => self.name_can_reject(value, unknown),
            "AssignmentExpression" => value.node("right").is_some_and(|right| self.can_reject(right, unknown)),
            _ => unknown,
        }
    }

    pub fn can_store_failure(&mut self, value: Node<'v>) -> bool {
        self.can_reject(value, false)
    }
}
