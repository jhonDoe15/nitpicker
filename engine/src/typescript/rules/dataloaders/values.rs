//! `batch-values.mts`: what is wrong with a value a batch function returns.
use crate::engine::nodes::breadth_first;
use crate::typescript::rules::security_values::{is_function_node, resolve_constant};
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_quality::test_calls::resolve_function;
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub enum Kind {
    Empty,
    Lookup,
    Unmapped,
}

const ROW_METHODS: [&str; 6] = ["find", "findMany", "findAll", "findBy", "findByIds", "getRawMany"];
const MAX_DERIVATION: usize = 3;
const LOOKUPS: [&str; 2] = ["get", "find"];
const PROMISE_WRAPPERS: [&str; 2] = ["all", "resolve"];

struct Scope<'c, 'a, 's> {
    keys: &'c str,
    scopes: &'c Scopes<'a, 's>,
}

fn unwrap_once(node: Node) -> Option<Node> {
    if node.is("AwaitExpression") {
        return node.node("argument");
    }
    if node.is("TSAsExpression") || node.is("TSSatisfiesExpression") {
        return node.node("expression");
    }
    if !node.is("CallExpression") {
        return None;
    }
    let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let arguments = node.nodes("arguments");
    let wrapper = name_of(callee.node("object")).as_deref() == Some("Promise")
        && name_of(callee.node("property")).is_some_and(|name| PROMISE_WRAPPERS.contains(&name.as_str()))
        && node.list("arguments").len() == 1;
    if wrapper { arguments.first().copied() } else { None }
}

fn unwrap_value(node: Node) -> Node {
    let mut current = node;
    while let Some(next) = unwrap_once(current) {
        current = next;
    }
    current
}

fn method_of(call: Node) -> Option<String> {
    call.node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| name_of(callee.node("property")))
}

fn is_row_query(call: Node) -> bool {
    let method = method_of(call).unwrap_or_default();
    ROW_METHODS.contains(&method.as_str())
        && !(method == "find"
            && call
                .list("arguments")
                .first()
                .copied()
                .flatten()
                .is_some_and(is_function_node))
}

/// The node and everything under it, breadth first, like `descendants` of the ESLint rule.
fn descendants(root: Node) -> Vec<Node> {
    breadth_first(root, Node::children)
}
fn uses_name(node: Node, names: &HashSet<String>) -> bool {
    !names.is_empty()
        && descendants(node)
            .into_iter()
            .any(|item| item.is("Identifier") && item.name().is_some_and(|name| names.contains(name.as_ref())))
}

fn origins_of<'s>(node: Node<'s>, scopes: &Scopes<'_, 's>) -> Vec<Node<'s>> {
    descendants(node)
        .into_iter()
        .filter(|item| item.is("Identifier"))
        .filter_map(|item| resolve_constant(scopes, Some(item)).filter(|origin| *origin != item))
        .collect()
}

impl<'s> Scope<'_, '_, 's> {
    fn derives_from_keys(&self, node: Node<'s>) -> bool {
        let names = HashSet::from([self.keys.to_string()]);
        let mut layers = vec![vec![node]];
        let mut index = 0;
        while index < layers.len() {
            if layers[index].iter().any(|item| uses_name(*item, &names)) {
                return true;
            }
            let next: Vec<Node> = layers[index]
                .iter()
                .flat_map(|item| origins_of(*item, self.scopes))
                .collect();
            if layers.len() <= MAX_DERIVATION && !next.is_empty() {
                layers.push(next);
            }
            index += 1;
        }
        false
    }

    fn is_guarded_by_keys(&self, node: Node<'s>) -> bool {
        node.ancestors().any(|ancestor| {
            ancestor.is("IfStatement") && ancestor.node("test").is_some_and(|test| self.derives_from_keys(test))
        })
    }

    fn prefilled_map(&self, receiver: Node<'s>) -> bool {
        let origin = if receiver.is("Identifier") {
            resolve_constant(self.scopes, Some(receiver))
        } else {
            None
        };
        let keys = HashSet::from([self.keys.to_string()]);
        origin.is_some_and(|origin| {
            origin.is("NewExpression")
                && name_of(origin.node("callee")).as_deref() == Some("Map")
                && origin
                    .nodes("arguments")
                    .into_iter()
                    .any(|argument| uses_name(argument, &keys))
        })
    }

    fn is_key_lookup(&self, node: Node<'s>, params: &HashSet<String>) -> bool {
        if !node.is("CallExpression") || !method_of(node).is_some_and(|method| LOOKUPS.contains(&method.as_str())) {
            return false;
        }
        if !node
            .nodes("arguments")
            .into_iter()
            .any(|argument| uses_name(argument, params))
        {
            return false;
        }
        let owner = node
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(|callee| callee.node("object"));
        !owner.is_some_and(|owner| self.prefilled_map(owner))
    }

    fn first_assertion(&self, callback: Node<'s>, params: &HashSet<String>) -> Option<Node<'s>> {
        descendants(callback).into_iter().find(|node| {
            node.is("TSNonNullExpression")
                && node
                    .node("expression")
                    .is_some_and(|inner| self.is_key_lookup(inner, params))
        })
    }

    fn only_throws(&self, callee: Option<Node<'s>>) -> bool {
        let body = resolve_function(self.scopes, callee)
            .filter(|function| is_function_node(*function))
            .and_then(|function| function.node("body"));
        body.is_some_and(|body| {
            let statements = body.list("body");
            body.is("BlockStatement")
                && statements.len() == 1
                && statements[0].is_some_and(|only| only.is("ThrowStatement"))
        })
    }

    /// `reachableNodes`: everything under the root, following constants to their initializers.
    fn contains_lookup(&self, root: Node<'s>, params: &HashSet<String>) -> bool {
        let mut seen: HashSet<u32> = HashSet::new();
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            if !seen.insert(node.index) {
                continue;
            }
            if self.is_key_lookup(node, params) {
                return true;
            }
            let origin = if node.is("Identifier") {
                resolve_constant(self.scopes, Some(node)).filter(|origin| *origin != node)
            } else {
                None
            };
            pending.extend(origin);
            pending.extend(node.children());
        }
        false
    }

    fn throws_on_missing(&self, node: Node<'s>, params: &HashSet<String>) -> bool {
        std::iter::once(node).chain(node.ancestors()).any(|ancestor| {
            let condition = missing_condition(ancestor);
            condition.is_some_and(|condition| condition != ancestor && self.contains_lookup(condition, params))
        })
    }

    fn first_throw(&self, callback: Node<'s>, params: &HashSet<String>) -> Option<Node<'s>> {
        descendants(callback).into_iter().find(|node| {
            let throws_here =
                node.is("ThrowStatement") || (node.is("CallExpression") && self.only_throws(node.node("callee")));
            throws_here && self.throws_on_missing(*node, params)
        })
    }

    fn map_problem(&self, call: Node<'s>) -> Option<(Kind, Node<'s>)> {
        let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
        let over_keys = name_of(callee.node("property")).as_deref() == Some("map")
            && name_of(callee.node("object")).as_deref() == Some(self.keys);
        let callback = call
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .filter(|_| over_keys)?;
        let params = param_names_of(callback);
        let first = self
            .first_assertion(callback, &params)
            .or_else(|| self.first_throw(callback, &params))?;
        Some((Kind::Lookup, first))
    }

    fn rows_problem(&self, call: Node<'s>) -> Option<(Kind, Node<'s>)> {
        let callee = call.node("callee");
        let receiver = callee
            .filter(|callee| callee.is("MemberExpression") && method_of(call).as_deref() == Some("map"))
            .and_then(|callee| resolve_constant(self.scopes, callee.node("object")))
            .map(unwrap_value);
        let source = receiver.unwrap_or(call);
        (source.is("CallExpression") && is_row_query(source)).then_some((Kind::Unmapped, call))
    }

    fn value_problem(&self, value: Node<'s>) -> Option<(Kind, Node<'s>)> {
        let (inner, direct) = resolved_value(value, self.scopes)?;
        if inner.is("ArrayExpression") {
            let empty = direct && inner.list("elements").is_empty() && !self.is_guarded_by_keys(value);
            return empty.then_some((Kind::Empty, value));
        }
        if inner.is("CallExpression") {
            self.map_problem(inner).or_else(|| self.rows_problem(inner))
        } else {
            None
        }
    }
}

fn missing_condition(node: Node) -> Option<Node> {
    let parent = node.parent()?;
    if parent.is("IfStatement") || parent.is("ConditionalExpression") {
        return parent.node("test");
    }
    if parent.is("LogicalExpression") {
        parent.node("left")
    } else {
        None
    }
}

fn param_names_of(callback: Node) -> HashSet<String> {
    if !is_function_node(callback) {
        return HashSet::new();
    }
    callback
        .nodes("params")
        .into_iter()
        .filter_map(|param| name_of(Some(param)))
        .collect()
}

/// `resolvedValue`: the value through awaits, assertions, `Promise.all`/`resolve` and constants, and whether no constant
/// was followed. An identifier that names no constant gives nothing.
fn resolved_value<'s>(value: Node<'s>, scopes: &Scopes<'_, 's>) -> Option<(Node<'s>, bool)> {
    let mut inner = unwrap_value(value);
    let mut seen = vec![inner];
    while inner.is("Identifier") {
        inner = unwrap_value(resolve_constant(scopes, Some(inner))?);
        if seen.contains(&inner) {
            return None;
        }
        seen.push(inner);
    }
    Some((inner, seen.len() == 1))
}

pub fn problems_of<'s>(values: &[Node<'s>], keys: &str, scopes: &Scopes<'_, 's>) -> Vec<(Kind, Node<'s>)> {
    let scope = Scope { keys, scopes };
    values.iter().filter_map(|value| scope.value_problem(*value)).collect()
}
