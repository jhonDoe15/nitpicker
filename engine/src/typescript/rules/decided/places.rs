//! Where a file has something to decide. Everything else is not followed: most functions have no condition at all.
use super::flow::sites::coercion_of;
use crate::typescript::rules::support::view::{Node, View};

const CHOICES: [&str; 2] = ["ConditionalExpression", "LogicalExpression"];
const TESTS: [&str; 5] = [
    "DoWhileStatement",
    "ForStatement",
    "IfStatement",
    "SwitchStatement",
    "WhileStatement",
];
const COERCIONS: [&str; 2] = ["CallExpression", "UnaryExpression"];

/// The places by their numbers in the view, in order.
pub struct Places {
    choices: Vec<u32>,
    coercions: Vec<u32>,
    all: Vec<u32>,
}

impl Places {
    pub fn of(view: &View) -> Places {
        let of_kinds = |kinds: &[&str]| kinds.iter().flat_map(|kind| view.of_kind(kind)).collect::<Vec<Node>>();
        let sorted = |nodes: Vec<Node>| {
            let mut places: Vec<u32> = nodes.iter().map(|node| node.index).collect();
            places.sort_unstable();
            places
        };
        let choices = sorted(of_kinds(&CHOICES));
        let mut coercions = of_kinds(&COERCIONS);
        coercions.retain(|node| coercion_of(*node).is_some());
        let coercions = sorted(coercions);
        let mut all = sorted(of_kinds(&TESTS));
        all.extend(choices.iter().chain(&coercions));
        all.sort_unstable();
        Places {
            choices,
            coercions,
            all,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Whether the node is or holds anything to decide, in nested functions too.
    pub fn any_in(&self, node: Node) -> bool {
        node.spans_one_of(&self.all)
    }

    /// Whether the node is or holds a conditional or a logical expression.
    pub fn choice_in(&self, node: Node) -> bool {
        node.spans_one_of(&self.choices)
    }

    /// Whether the node is or holds a `Boolean(x)` or `!!x`.
    pub fn coercion_in(&self, node: Node) -> bool {
        node.spans_one_of(&self.coercions)
    }
}
