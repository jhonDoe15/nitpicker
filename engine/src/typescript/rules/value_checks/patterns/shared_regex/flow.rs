//! `enclosingScope`, `isLoopCondition`, `isInLoopWithout` and `areExclusive` of `regex-bindings.mts`.
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::support::view::Node;

const TYPE_WRAPPERS: &[&str] = &[
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
    "ChainExpression",
];
const LOOPS: &[&str] = &[
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
];
const CONDITION_LOOPS: &[&str] = &["WhileStatement", "DoWhileStatement", "ForStatement"];
const LOOP_TEST_WRAPPERS: &[&str] = &[
    "AssignmentExpression",
    "BinaryExpression",
    "UnaryExpression",
    "LogicalExpression",
];

pub fn enclosing_scope(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| {
        is_function_node(*ancestor)
            || ancestor.is("PropertyDefinition")
            || ancestor.is("StaticBlock")
            || ancestor.is("Program")
    })
}

pub fn is_loop_condition(call: Node) -> bool {
    let mut child = call;
    for parent in call.ancestors() {
        if CONDITION_LOOPS.contains(&parent.kind()) {
            return parent.node("test") == Some(child);
        }
        if !(LOOP_TEST_WRAPPERS.contains(&parent.kind()) || TYPE_WRAPPERS.contains(&parent.kind())) {
            return false;
        }
        child = parent;
    }
    false
}

pub fn is_in_loop_without(node: Node, scope: Option<Node>, inner: Node) -> bool {
    for ancestor in node.ancestors() {
        if Some(ancestor) == scope {
            return false;
        }
        if LOOPS.contains(&ancestor.kind()) && !ancestor.contains(inner) {
            return true;
        }
    }
    false
}

fn branches_of(owner: Node) -> Vec<Node> {
    if owner.is("IfStatement") || owner.is("ConditionalExpression") {
        return owner
            .node("consequent")
            .into_iter()
            .chain(owner.node("alternate"))
            .collect();
    }
    if owner.is("SwitchStatement") {
        owner.nodes("cases")
    } else {
        Vec::new()
    }
}

fn branch_of<'v>(owner: Node<'v>, node: Node) -> Option<Node<'v>> {
    branches_of(owner).into_iter().find(|branch| branch.contains(node))
}

pub fn are_exclusive(left: Node, right: Node) -> bool {
    let Some(shared) = left.ancestors().find(|ancestor| ancestor.contains(right)) else {
        return false;
    };
    match (branch_of(shared, left), branch_of(shared, right)) {
        (Some(left), Some(right)) => left != right,
        _ => false,
    }
}
