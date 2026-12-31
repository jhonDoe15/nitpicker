//! The operations on whole numbers that go wrong for some values: which of them a statement holds.
use crate::conditions::node::{Node, Tree, Width};
use crate::conditions::widths::Label;
use crate::near::findings::literals::js_parse;
use std::collections::VecDeque;

pub enum Kind {
    /// `a - b < 0`, with the operator as if the difference stood on the left.
    Difference { difference: Tree, operator: &'static str },
    /// `x % 2 == 1`
    Remainder { dividend: Tree },
    /// `Math.abs(x) % n` or `items[Math.abs(x)]`
    Absolute { argument: Tree, used_as: &'static str },
    /// `return a - b` in a comparison method.
    Comparer { difference: Tree },
}

pub struct Candidate {
    pub node: Tree,
    pub kind: Kind,
}

fn number(node: &Node) -> Option<f64> {
    let is_number = node.is_literal("number");
    is_number.then(|| node.value.as_deref().map_or(f64::NAN, js_parse))
}

fn is_zero(node: &Tree) -> bool {
    number(node) == Some(0.0)
}

fn is_positive(node: &Tree) -> bool {
    number(node).is_some_and(|value| value > 0.0 && value.fract() == 0.0)
}

fn is_typed_difference(node: &Tree) -> bool {
    node.is("binary") && node.value_is("-") && node.width.is_some()
}

fn difference_of(node: &Tree) -> Option<Kind> {
    let operator = ["<", "<=", ">", ">="]
        .into_iter()
        .find(|operator| node.value_is(operator))?;
    let left = node.children.first();
    let right = node.children.get(1);
    let is_test = |difference: Option<&Tree>, zero: Option<&Tree>| {
        difference.is_some_and(is_typed_difference) && zero.is_some_and(is_zero)
    };
    if is_test(left, right) {
        let difference = left?.clone();
        return Some(Kind::Difference { difference, operator });
    }
    let flipped = match operator {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        _ => "<=",
    };
    let difference = right.filter(|_| is_test(right, left))?.clone();
    Some(Kind::Difference {
        difference,
        operator: flipped,
    })
}

fn remainder_of(node: &Tree) -> Option<Kind> {
    if !node.value_in(&["==", "!=", "===", "!=="]) {
        return None;
    }
    let other = |at: usize| (at < 2).then(|| node.children.get(1 - at)).flatten();
    let is_test =
        |(at, side): &(usize, &Tree)| side.is("binary") && side.value_is("%") && other(*at).is_some_and(is_positive);
    let (_, found) = node.children.iter().enumerate().find(is_test)?;
    found.children.get(1).filter(|modulus| is_positive(modulus))?;
    Some(Kind::Remainder {
        dividend: found.first().clone(),
    })
}

fn label_of(width: Option<Width>) -> Option<Label> {
    width.and_then(Label::of)
}

/// The argument of an absolute value that has the type of its result.
fn argument_of_absolute(node: Option<&Tree>) -> Option<Tree> {
    let node = node.filter(|node| node.is("call") && node.operation == Some("abs") && node.width.is_some())?;
    let argument = node.child(1);
    (label_of(node.width) == label_of(argument.width)).then(|| argument.clone())
}

fn absolute_of(node: &Tree) -> Option<Kind> {
    let (argument, used_as) = if node.is("binary") && node.value_is("%") {
        (argument_of_absolute(node.children.first()), "a bucket")
    } else if node.is("index") {
        (argument_of_absolute(node.children.get(1)), "an index")
    } else {
        (None, "")
    };
    argument.map(|argument| Kind::Absolute { argument, used_as })
}

/// Whether the unit is a `compareTo` or `compare`.
fn is_comparer(name: &str) -> bool {
    let Some((method, _)) = name.split_once('(') else {
        return false;
    };
    let (owner, method) = method
        .rsplit_once('.')
        .map_or((None, method), |(owner, method)| (Some(owner), method));
    let is_path = |owner: &str| {
        !owner.is_empty()
            && owner
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'.'))
    };
    matches!(method, "compareTo" | "compare") && owner.is_none_or(is_path)
}

fn comparer_return(root: &Tree, unit: &str) -> Option<Candidate> {
    let returned = root.children.first().filter(|_| root.is("return"))?;
    (is_typed_difference(returned) && is_comparer(unit)).then(|| Candidate {
        node: returned.clone(),
        kind: Kind::Comparer {
            difference: returned.clone(),
        },
    })
}

/// The nodes of a statement or operand, level by level, without the conditions, lambdas and blocks it holds.
fn plain_nodes(root: &Tree) -> Vec<Tree> {
    let mut nodes = Vec::new();
    let mut pending = VecDeque::from([(root, true)]);
    while let Some((node, is_root)) = pending.pop_front() {
        nodes.push(node.clone());
        if is_root || !(node.is_chain() || node.is("lambda") || node.is("block")) {
            pending.extend(node.children.iter().map(|child| (child, false)));
        }
    }
    nodes
}

pub fn candidates(root: &Tree, unit: &str) -> Vec<Candidate> {
    let mut found: Vec<Candidate> = comparer_return(root, unit).into_iter().collect();
    for node in plain_nodes(root) {
        let comparison = || difference_of(&node).or_else(|| remainder_of(&node));
        let kinds = [node.is("binary").then(comparison).flatten(), absolute_of(&node)];
        found.extend(kinds.into_iter().flatten().map(|kind| Candidate {
            node: node.clone(),
            kind,
        }));
    }
    found
}
