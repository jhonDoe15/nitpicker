//! `both-orders.mts`: a comparator whose first condition gives `(a, b)` and `(b, a)` the same sign.
use super::checks::{and_arms, missing_operand, or_arms, present_operand};
use super::outcomes::{Branch, Comparator, first_decision, leaves, number_of};
use crate::typescript::rules::react::is_property_name;
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, unwrap};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const EQUAL: [&str; 2] = ["===", "=="];
const DIFFERENT: [&str; 2] = ["!==", "!="];

type Arms = for<'v> fn(Node<'v>) -> Vec<Node<'v>>;
const ARMS: [Arms; 2] = [and_arms, or_arms];

struct Texts<'c, 'v> {
    text: &'c str,
    comparator: &'c Comparator<'v>,
}

impl Texts<'_, '_> {
    fn plain(&self, node: Node) -> String {
        self.text[node.start() as usize..node.end() as usize].to_string()
    }

    fn other(&self, node: Node) -> Option<&str> {
        let name = node
            .name()
            .filter(|_| node.is("Identifier") && !is_property_name(node))?;
        (name == self.comparator.left.as_str() || name == self.comparator.right.as_str()).then(|| self.opposite(&name))
    }

    fn opposite(&self, name: &str) -> &str {
        let Comparator { left, right, .. } = self.comparator;
        if name == left.as_str() { right } else { left }
    }

    /// The text of the node with the two parameters swapped.
    fn swapped(&self, node: Node) -> String {
        let mut names: Vec<(usize, &str)> = Vec::new();
        let mut pending = vec![node];
        while let Some(each) = pending.pop() {
            names.extend(self.other(each).map(|name| (each.start() as usize, name)));
            pending.extend(each.children());
        }
        names.sort_unstable();
        let (mut swapped, mut from) = (String::new(), node.start() as usize);
        for (start, name) in names {
            swapped.push_str(&self.text[from..start]);
            swapped.push_str(name);
            from = start + self.opposite(name).len();
        }
        swapped + &self.text[from..node.end() as usize]
    }

    fn difference(&self, node: Option<Node>) -> Option<(String, String)> {
        let value = unwrap(node?, ASSERTION_FORMS);
        let subtracts = value.is("BinaryExpression") && value.text("operator").as_deref() == Some("-");
        if subtracts {
            Some((self.plain(value.node("left")?), self.plain(value.node("right")?)))
        } else {
            None
        }
    }
}

/// The operator and both sides of a comparison for equality or difference with one of `operators`.
fn compared<'v>(node: Node<'v>, operators: &[&str]) -> Option<(String, Node<'v>, Node<'v>)> {
    let operator = node
        .text("operator")
        .filter(|operator| node.is("BinaryExpression") && operators.contains(&operator.as_ref()))?;
    Some((operator.into_owned(), node.node("left")?, node.node("right")?))
}

fn comparison_key(node: Node, text_of: &dyn Fn(Node) -> String) -> Vec<String> {
    let found = compared(node, &EQUAL).or_else(|| compared(node, &DIFFERENT));
    let Some((operator, left, right)) = found else {
        return vec![text_of(node)];
    };
    let mut sides = [text_of(left), text_of(right)];
    sides.sort();
    let [first, last] = sides;
    vec![operator, first, last]
}

fn is_symmetric(test: Node, texts: &Texts) -> bool {
    if texts.plain(test) == texts.swapped(test) {
        return false;
    }
    ARMS.iter().any(|arms| {
        let tests = leaves(test, *arms);
        let keys: HashSet<Vec<String>> = tests
            .iter()
            .map(|each| comparison_key(*each, &|node| texts.plain(node)))
            .collect();
        tests
            .iter()
            .all(|each| keys.contains(&comparison_key(*each, &|node| texts.swapped(node))))
    })
}

fn sign_of(node: Option<Node>) -> i8 {
    let value = node
        .and_then(|node| number_of(unwrap(node, ASSERTION_FORMS)))
        .unwrap_or(0.0);
    i8::from(value > 0.0) - i8::from(value < 0.0)
}

/// Whether the test compares a value of one side with the same value of the other, with one of `operators`.
fn compares_sides(test: Node, operators: &[&str], texts: &Texts) -> bool {
    ARMS.iter()
        .flat_map(|arms| leaves(test, *arms))
        .any(|each| compared(each, operators).is_some_and(|(_, left, right)| texts.plain(left) == texts.swapped(right)))
}

fn same_constant(decision: &Branch, texts: &Texts) -> bool {
    is_symmetric(decision.test, texts)
        && ((sign_of(decision.outcome) != 0 && !compares_sides(decision.test, &EQUAL, texts))
            || (sign_of(decision.otherwise) != 0 && !compares_sides(decision.test, &DIFFERENT, texts)))
}

fn same_as_difference(decision: &Branch, texts: &Texts) -> bool {
    let tests = leaves(decision.test, and_arms);
    let missing = tests.iter().find_map(|test| missing_operand(*test));
    let present = tests.iter().find_map(|test| present_operand(*test));
    let (Some(difference), Some(missing), Some(present)) = (texts.difference(decision.otherwise), missing, present)
    else {
        return false;
    };
    if tests.len() != 2 || texts.plain(present) != texts.swapped(missing) {
        return false;
    }
    let sides = (texts.plain(missing), texts.plain(present));
    match sign_of(decision.outcome) {
        1 => difference == sides,
        -1 => difference == (sides.1, sides.0),
        _ => false,
    }
}

/// `answersAlike`: the first condition of a comparator, when both orders of two items can get the same sign from it.
pub fn answers_alike<'v>(text: &str, comparator: &Comparator<'v>) -> Option<Node<'v>> {
    let decision = first_decision(comparator.function)?;
    let texts = Texts { text, comparator };
    (same_constant(&decision, &texts) || same_as_difference(&decision, &texts)).then_some(decision.node)
}
