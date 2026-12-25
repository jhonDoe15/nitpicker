//! The syntax helpers the pattern and replacement rules share: unwrapping, constants, string values, operands.
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashMap;
use std::rc::Rc;

const WRAPPERS: &[&str] = &[
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
    "ChainExpression",
];
const TYPE_WRAPPERS: &[&str] = &[
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
];
const MAX_RESOLVE_DEPTH: usize = 8;

/// `unwrapped`: the expression under type assertions and optional chains.
pub fn unwrapped(node: Node) -> Node {
    unwrap(node, WRAPPERS)
}

/// `stringValue`: a string literal or a template without placeholders.
pub fn string_value(node: Option<Node>) -> Option<String> {
    let node = node?;
    if node.is("Literal") {
        return node.text("value").map(|text| text.into_owned());
    }
    if node.is("TemplateLiteral") && node.nodes("expressions").is_empty() {
        let quasi = node.nodes("quasis").into_iter().next()?;
        return match quasi.get("value") {
            Value::Node(index) => node.view.at(index).text("cooked").map(|text| text.into_owned()),
            _ => None,
        };
    }
    None
}

/// `calleeNameOf`: a called name, or the property of a plain member callee.
pub fn callee_name_of(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return name_of(Some(callee));
    }
    (callee.is("MemberExpression") && !callee.flag("computed"))
        .then(|| name_of(callee.node("property")))
        .flatten()
}

/// `operandsOf`: the operands of a chain of one operator, found level by level.
pub fn operands_of<'v>(root: Node<'v>, operator: &str) -> Vec<Node<'v>> {
    let mut pending = vec![root];
    let mut operands = Vec::new();
    let mut index = 0;
    while index < pending.len() {
        let node = pending[index];
        index += 1;
        let join = (node.is("LogicalExpression") || node.is("BinaryExpression"))
            && node.text("operator").as_deref() == Some(operator);
        match (join, node.node("left"), node.node("right")) {
            (true, Some(left), Some(right)) => pending.extend([left, right]),
            _ => operands.push(node),
        }
    }
    operands
}

fn unwrap_types(node: Node) -> Node {
    unwrap(node, TYPE_WRAPPERS)
}

fn constant_initializer<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>, depth: usize) -> Option<Node<'v>> {
    if !node.is("Identifier") || depth > MAX_RESOLVE_DEPTH {
        return None;
    }
    let definitions = scopes.defs(scopes.variable_named(node)?);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let declaration = definition.node.parent()?;
    let constant = definition.kind == DefKind::Variable
        && declaration.text("kind").as_deref() == Some("const")
        && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    if constant { definition.node.node("init") } else { None }
}

/// `resolveConstant`: follows `const` identifiers to their initializers, looking through type assertions.
pub fn resolve_constant<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Node<'v> {
    let mut chain = vec![unwrap_types(node)];
    let mut index = 0;
    while index < chain.len() {
        if let Some(next) = constant_initializer(scopes, chain[index], index) {
            chain.push(unwrap_types(next));
        }
        index += 1;
    }
    chain[chain.len() - 1]
}

/// The operands of one operator's chains that `pick` keeps, in `operands_of` order, remembered per chain node, so
/// asking about every link of a long chain costs its length once and not its length squared.
pub struct PickedOperands<'v, T> {
    operator: &'static str,
    pick: fn(Node<'v>) -> Option<T>,
    known: HashMap<u32, Picked<'v, T>>,
}

/// Kept operands with their depth under the chain node, each depth being the stored one plus `lift`.
struct Picked<'v, T> {
    lift: u32,
    parts: Rc<Vec<(u32, Node<'v>, T)>>,
}

impl<T> Clone for Picked<'_, T> {
    fn clone(&self) -> Self {
        Picked {
            lift: self.lift,
            parts: self.parts.clone(),
        }
    }
}

impl<'v, T: Clone> PickedOperands<'v, T> {
    pub fn new(operator: &'static str, pick: fn(Node<'v>) -> Option<T>) -> Self {
        PickedOperands {
            operator,
            pick,
            known: HashMap::new(),
        }
    }

    pub fn of(&mut self, root: Node<'v>) -> Vec<(Node<'v>, T)> {
        let mut pending = vec![(root, false)];
        while let Some((node, joined)) = pending.pop() {
            if self.known.contains_key(&node.index) {
                continue;
            }
            match (self.sides(node), joined) {
                (Some((left, right)), true) => {
                    let picked = lifted(self.known[&left.index].clone(), self.known[&right.index].clone());
                    self.known.insert(node.index, picked);
                }
                (Some((left, right)), false) => pending.extend([(node, true), (right, false), (left, false)]),
                (None, _) => {
                    let parts = (self.pick)(node).map(|kept| vec![(0, node, kept)]).unwrap_or_default();
                    self.known.insert(
                        node.index,
                        Picked {
                            lift: 0,
                            parts: Rc::new(parts),
                        },
                    );
                }
            }
        }
        self.known[&root.index]
            .parts
            .iter()
            .map(|(_, node, kept)| (*node, kept.clone()))
            .collect()
    }

    fn sides(&self, node: Node<'v>) -> Option<(Node<'v>, Node<'v>)> {
        let join = (node.is("LogicalExpression") || node.is("BinaryExpression"))
            && node.text("operator").as_deref() == Some(self.operator);
        join.then(|| node.node("left").zip(node.node("right"))).flatten()
    }
}

/// The operands of a node from those of its two sides, one level deeper: level by level, the left side's first.
fn lifted<'v, T: Clone>(left: Picked<'v, T>, right: Picked<'v, T>) -> Picked<'v, T> {
    match (left.parts.is_empty(), right.parts.is_empty()) {
        (_, true) => Picked {
            lift: left.lift + 1,
            ..left
        },
        (true, false) => Picked {
            lift: right.lift + 1,
            ..right
        },
        (false, false) => {
            let depths = |picked: &Picked<'v, T>| {
                picked
                    .parts
                    .iter()
                    .map(|(depth, node, kept)| (depth + picked.lift + 1, *node, kept.clone()))
                    .collect::<Vec<_>>()
            };
            let (left, right) = (depths(&left), depths(&right));
            let mut parts = Vec::with_capacity(left.len() + right.len());
            let (mut lefts, mut rights) = (left.into_iter().peekable(), right.into_iter().peekable());
            while let (Some(next_left), Some(next_right)) = (lefts.peek(), rights.peek()) {
                let item = if next_left.0 <= next_right.0 {
                    lefts.next()
                } else {
                    rights.next()
                };
                parts.extend(item);
            }
            parts.extend(lefts.chain(rights));
            Picked {
                lift: 0,
                parts: Rc::new(parts),
            }
        }
    }
}
