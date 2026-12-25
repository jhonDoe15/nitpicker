//! `keys/branches.mts`: filters with a condition, read once for each way that the condition can go.
use super::Tables;
use crate::typescript::rules::support::view::Node;
use std::cell::RefCell;

const MAX_BRANCHES: usize = 32;

/// Which way each condition goes, told by its text, and the first condition asked about that has no way yet.
#[derive(Default)]
pub struct Branches {
    ways: Vec<(String, bool)>,
    open: RefCell<Option<String>>,
}

impl Branches {
    /// The way of a condition, or nothing while both are open.
    fn pick(&self, condition: String) -> Option<bool> {
        let way = self
            .ways
            .iter()
            .find(|(known, _)| *known == condition)
            .map(|(_, way)| *way);
        if way.is_none() {
            self.open.borrow_mut().get_or_insert(condition);
        }
        way
    }

    fn with(&self, condition: &str, way: bool) -> Branches {
        let mut ways = self.ways.clone();
        ways.push((condition.to_string(), way));
        Branches {
            ways,
            open: RefCell::default(),
        }
    }
}

/// `holdsInEachBranch`.
pub fn holds_in_each_branch(holds: impl Fn(&Branches) -> bool) -> bool {
    let mut pending = vec![Branches::default()];
    let mut next = 0;
    while let Some(branches) = pending.get(next) {
        next += 1;
        if holds(branches) {
            continue;
        }
        let Some(open) = branches.open.take() else { return false };
        let ways = [branches.with(&open, true), branches.with(&open, false)];
        if pending.len() >= MAX_BRANCHES {
            return false;
        }
        pending.extend(ways);
    }
    true
}

/// `choiceOf`: a condition, and what stands for it when it holds and when it does not.
fn choice_of(node: Node) -> Option<(Node, Option<Node>, Option<Node>)> {
    if node.is("ConditionalExpression") {
        return Some((node.node("test")?, node.node("consequent"), node.node("alternate")));
    }
    let both = node.is("LogicalExpression") && node.text("operator").as_deref() == Some("&&");
    if both {
        Some((node.node("left")?, node.node("right"), None))
    } else {
        None
    }
}

/// `chosen`.
pub fn chosen<'s>(tables: &Tables<'_, '_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    let mut target = tables.resolved(node);
    while let Some((test, held, other)) = choice_of(target) {
        let condition = format!("{}{}", tables.within, tables.label_of(test).unwrap_or_default());
        let way = tables.branches?.pick(condition)?;
        target = tables.resolved(if way { held? } else { other? });
    }
    Some(target)
}
