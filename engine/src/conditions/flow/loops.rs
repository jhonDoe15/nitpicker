//! What a loop says about its body: its test holds, or its variable is in the range it counts through.
use super::Flow;
use crate::conditions::facts::Facts;
use crate::conditions::node::{Node, Tree, binary, literal};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Exclusive,
    Inclusive,
    Descending,
}

struct Range {
    low: Tree,
    high: Tree,
    shape: Shape,
}

pub struct Entry<'n> {
    pub test: Option<&'n Tree>,
    pub facts: Facts,
}

fn is_plain_bound(node: &Node) -> bool {
    !node.is("literal") || node.literal == Some("number")
}

fn python_range(iterated: &Node) -> Option<Range> {
    let (callee, operands) = iterated.children.split_first()?;
    let is_range = callee.is_name("free") && callee.value_is("range");
    if !is_range || operands.iter().any(|operand| operand.is("expression")) {
        return None;
    }
    let range = |low: &Tree, high: &Tree, shape: Shape| {
        Some(Range {
            low: low.clone(),
            high: high.clone(),
            shape,
        })
    };
    match operands {
        [high] => {
            let zero = Node {
                start: iterated.start,
                ..literal("number", "0")
            };
            range(&Tree::new(zero), high, Shape::Exclusive)
        }
        [low, high] => range(low, high, Shape::Exclusive),
        [low, high, step] if step.is_literal("number") => range(low, high, Shape::Exclusive),
        [high, low, step] if step.is("unary") && step.value_is("-") && step.first().is("literal") => {
            range(low, high, Shape::Descending)
        }
        _ => None,
    }
}

fn kotlin_range(iterated: &Node) -> Option<Range> {
    let operator = iterated.value.as_deref();
    if iterated.is("binary") {
        let shape = match operator? {
            ".." | "..=" => Shape::Inclusive,
            "..<" => Shape::Exclusive,
            _ => return None,
        };
        return Some(Range {
            low: iterated.child(0).clone(),
            high: iterated.child(1).clone(),
            shape,
        });
    }
    let callee = iterated.children.first().filter(|callee| callee.is("member"))?;
    if !iterated.is("call") || iterated.children.len() != 2 {
        return None;
    }
    let (receiver, other) = (callee.children.first()?.clone(), iterated.child(1).clone());
    match callee.value.as_deref()? {
        "until" => Some(Range {
            low: receiver,
            high: other,
            shape: Shape::Exclusive,
        }),
        "downTo" => Some(Range {
            low: other,
            high: receiver,
            shape: Shape::Inclusive,
        }),
        _ => None,
    }
}

fn range_of(node: &Node) -> Option<Range> {
    let iterated = node.children.get(2)?;
    if !node.is("foreach") || !node.child(1).is("name") {
        return None;
    }
    let python = iterated.is("call").then(|| python_range(iterated)).flatten();
    python
        .or_else(|| kotlin_range(iterated))
        .filter(|range| is_plain_bound(&range.low) && is_plain_bound(&range.high))
}

pub fn is_integer_loop(node: &Node) -> bool {
    range_of(node).is_some()
}

fn counted(node: &Tree, flow: &Flow) -> Facts {
    let Some(Range { low, high, shape }) = range_of(node) else {
        return Facts::default();
    };
    let target = node.child(1);
    let test = |operator: &str, left: &Tree, right: &Tree| Tree::new(binary(operator, left, right));
    let (over, under) = match shape {
        Shape::Descending => ("<", "<="),
        Shape::Inclusive => ("<=", "<="),
        Shape::Exclusive => ("<=", "<"),
    };
    let condition = test("&&", &test(over, &low, target), &test(under, target, &high));
    let reason = || {
        format!(
            "the loop on line {} only runs for `{}` in `{}`",
            node.line(),
            target.source(),
            node.child(2).shown()
        )
    };
    let known = Rc::new(flow.fact(&condition, true, reason).into_iter().collect());
    flow.after(&known, node.children.last())
}

pub fn entry<'n>(node: &'n Tree, flow: &Flow) -> Entry<'n> {
    let test = match node.kind {
        "while" => node.children.first(),
        "for" => Some(node.child(1)).filter(|test| !test.is("none")),
        _ => None,
    };
    let Some(test) = test else {
        return Entry {
            test: None,
            facts: counted(node, flow),
        };
    };
    let reason = || format!("the loop on line {} only runs while `{}`", node.line(), test.shown());
    let known = Rc::new(flow.fact(test, true, reason).into_iter().collect());
    Entry {
        test: Some(test),
        facts: flow.after(&known, [test]),
    }
}
