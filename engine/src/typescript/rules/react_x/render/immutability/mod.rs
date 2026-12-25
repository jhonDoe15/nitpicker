//! `react-x/immutability`: props, state and their copies mutated in place, and functions that mutate a value from
//! outside them handed to JSX props, hook arguments or what a hook returns.
mod origins;

use super::components::{components, hint, hooks, is_hook_call, rets};
use super::{assignment_targets, enclosing_function, is_function, is_identifier, is_ref_name, member_chain, variable};
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::{callee_name, unwrap};
use crate::typescript::rules::support::scope::{ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;
use origins::{Frozen, frozen, is_handle_call, is_ref_chain, is_router_call, variable_origin};
use std::collections::HashMap;

pub const RULE: &str = "react-x/immutability";

const MUTATING_METHODS: [&str; 13] = [
    "add",
    "clear",
    "copyWithin",
    "delete",
    "fill",
    "pop",
    "push",
    "reverse",
    "set",
    "shift",
    "sort",
    "splice",
    "unshift",
];

const INDIRECT: &str = "This function may (indirectly) reassign or modify '{name}' after render, which can cause inconsistent behavior on \
                        subsequent renders. Consider using state instead.";

struct Mutation<'v> {
    binding: bool,
    function: Node<'v>,
    node: Node<'v>,
    root: Node<'v>,
    target: Node<'v>,
}

#[derive(Default)]
struct Facts<'v> {
    mutations: Vec<Mutation<'v>>,
    sinks: Vec<Node<'v>>,
}

impl<'v> Facts<'v> {
    fn push(&mut self, binding: bool, node: Node<'v>, target: Node<'v>, root: Node<'v>) {
        if let Some(function) = enclosing_function(node) {
            self.mutations.push(Mutation {
                binding,
                function,
                node,
                root,
                target,
            });
        }
    }

    fn member(&mut self, node: Node<'v>, target: Node<'v>) {
        if let Some(root) = member_chain(target)
            .first()
            .copied()
            .filter(|root| is_identifier(*root, None))
        {
            self.push(false, node, target, root);
        }
    }

    fn target(&mut self, node: Node<'v>, target: Node<'v>) {
        if target.is("Identifier") {
            self.push(true, node, target, target);
        } else {
            self.member(node, target);
        }
    }

    fn targets(&mut self, node: Node<'v>, left: Option<Node<'v>>) {
        for target in left.map(assignment_targets).unwrap_or_default() {
            self.target(node, target);
        }
    }

    fn visit(&mut self, node: Node<'v>) {
        match node.kind() {
            "AssignmentExpression" => self.targets(node, node.node("left")),
            "CallExpression" => {
                let callee = node.node("callee").map(unwrap);
                let method = callee
                    .filter(|callee| callee.is("MemberExpression"))
                    .and_then(|_| callee_name(node));
                if let (Some(callee), Some(true)) =
                    (callee, method.map(|method| MUTATING_METHODS.contains(&method.as_str())))
                {
                    if let Some(object) = callee.node("object") {
                        self.member(node, object);
                    }
                }
                if is_hook_call(node) {
                    self.sinks.extend(
                        node.nodes("arguments")
                            .into_iter()
                            .filter(|argument| !argument.is("SpreadElement")),
                    );
                }
            }
            "ForInStatement" | "ForOfStatement" => {
                let left = node.node("left").filter(|left| !left.is("VariableDeclaration"));
                self.targets(node, left);
            }
            "JSXAttribute" => {
                let value = node.node("value").filter(|value| value.is("JSXExpressionContainer"));
                if let Some(expression) = value
                    .and_then(|value| value.node("expression"))
                    .filter(|expression| !expression.is("JSXEmptyExpression"))
                {
                    self.sinks.push(expression);
                }
            }
            "UnaryExpression" if node.text("operator").as_deref() == Some("delete") => {
                if let Some(target) = node
                    .node("argument")
                    .map(unwrap)
                    .filter(|target| target.is("MemberExpression"))
                {
                    self.member(node, target);
                }
            }
            "UpdateExpression" => match node.node("argument").map(unwrap) {
                Some(target) if target.is("Identifier") => self.push(true, node, target, target),
                Some(target) if target.is("MemberExpression") => self.member(node, target),
                _ => {}
            },
            _ => {}
        }
    }
}

fn skipped(context: &Context, scopes: &Scopes, mutation: &Mutation) -> bool {
    let call = mutation.node.is("CallExpression");
    let router = call && (is_router_call(context, scopes, mutation.node) || is_handle_call(scopes, mutation.node));
    let reference = if mutation.target.is("Identifier") {
        mutation.target.name().is_some_and(|name| is_ref_name(&name))
    } else {
        is_ref_chain(scopes, mutation.target)
    };
    router || reference
}

/// `inferMutableFunctions`: each function, and the functions around it up to where the value is declared, that
/// changes a value it does not own, with the first such change.
fn mutable_functions<'v>(
    context: &Context,
    scopes: &Scopes<'_, 'v>,
    mutations: &[Mutation<'v>],
) -> HashMap<u32, (String, Node<'v>)> {
    let mut found = HashMap::new();
    for mutation in mutations {
        if skipped(context, scopes, mutation) {
            continue;
        }
        let Some(symbol) = variable(scopes, mutation.root) else {
            continue;
        };
        let origin = if mutation.binding {
            symbol
        } else {
            variable_origin(scopes, symbol, &mut Vec::new())
        };
        if scopes
            .scope_of(origin)
            .is_none_or(|(kind, _)| matches!(kind, ScopeKind::Global | ScopeKind::Module))
        {
            continue;
        }
        let declaration = super::defs_of(scopes, origin)
            .into_iter()
            .map(|definition| definition.name)
            .min_by_key(|name| name.start());
        let mut current = Some(mutation.function);
        while let Some(function) = current {
            if declaration.is_some_and(|declaration| enclosing_function(declaration) == Some(function)) {
                break;
            }
            found
                .entry(function.index)
                .or_insert_with(|| (scopes.name(origin).to_string(), mutation.node));
            current = enclosing_function(function);
        }
    }
    found
}

/// `resolveToFunctionNode`.
fn function_of<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>, seen: &mut Vec<Node<'v>>) -> Option<Node<'v>> {
    let expression = unwrap(node);
    if is_function(expression) {
        return Some(expression);
    }
    if !expression.is("Identifier") || seen.contains(&expression) {
        return None;
    }
    seen.push(expression);
    function_of(scopes, super::per_render::resolve_origin(scopes, expression)?, seen)
}

/// `getMutatedObject`.
fn mutated_object<'v>(mutation: &Mutation<'v>) -> Node<'v> {
    let target = unwrap(mutation.target);
    if mutation.node.is("CallExpression") || !target.is("MemberExpression") {
        return target;
    }
    target.node("object").map(unwrap).unwrap_or(target)
}

fn detail(origin: &Frozen) -> String {
    match origin {
        Frozen::Props(_) => "It is a prop of this component and must be treated as immutable.".to_string(),
        Frozen::State(_, hook) => {
            format!("It is a state value returned from '{hook}' and must be treated as immutable.")
        }
        Frozen::ShallowCopy(_, original) => {
            format!(
                "It is a shallow copy of '{original}'; mutating nested values through it mutates '{original}' in place."
            )
        }
        Frozen::Iterator(_, original) => format!("It is an element of '{original}' and must be treated as immutable."),
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut facts = Facts::default();
    for node in view.nodes() {
        facts.visit(node);
    }
    for hook in hooks(context) {
        facts.sinks.extend(rets(hook));
    }
    let mut reports: Vec<(Node, String)> = Vec::new();
    let mut reported: Vec<Node> = Vec::new();
    let functions = mutable_functions(context, scopes, &facts.mutations);
    if !functions.is_empty() {
        let mut sinks_done: Vec<Node> = Vec::new();
        for sink in &facts.sinks {
            if sinks_done.contains(sink) {
                continue;
            }
            let Some((name, node)) =
                function_of(scopes, *sink, &mut Vec::new()).and_then(|function| functions.get(&function.index))
            else {
                continue;
            };
            sinks_done.push(*sink);
            reported.push(*node);
            let message = INDIRECT.replace("{name}", name);
            reports.push((*sink, message));
            reports.push((*node, format!("This modifies '{name}'.")));
        }
    }
    let renders = components(context, hint::DEFAULT);
    for mutation in facts.mutations.iter().filter(|mutation| !mutation.binding) {
        if skipped(context, scopes, mutation) {
            continue;
        }
        let Some(symbol) = variable(scopes, mutation.root) else {
            continue;
        };
        let Some(origin) = frozen(context, scopes, symbol, &renders, &mut Vec::new()) else {
            continue;
        };
        if matches!(origin, Frozen::ShallowCopy(..)) && !mutated_object(mutation).is("MemberExpression") {
            continue;
        }
        if reported.contains(&mutation.node) {
            continue;
        }
        reported.push(mutation.node);
        reports.push((
            mutation.node,
            format!("Do not mutate '{}' directly. {}.", origin.name(), detail(&origin)),
        ));
    }
    for (node, message) in reports {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
