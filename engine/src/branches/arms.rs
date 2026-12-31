//! The branches of a function that belong together: the arms of an `if` with its `else if`s, of a ternary and of a
//! switch.
use crate::near::tree::{Tree, is_jump};
use crate::near::walk::{nodes, only_statement};
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    If,
    Ternary,
    Switch,
    /// A switch without a subject, whose arms are conditions.
    When,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::If => "if",
            Kind::Ternary => "ternary",
            Kind::Switch => "switch",
            Kind::When => "when",
        }
    }
}

pub struct Arm<'t> {
    pub condition: Option<&'t Tree>,
    /// The labels of an arm of a switch.
    pub labels: Option<&'t [Tree]>,
    pub body: &'t Tree,
    pub start: Option<i64>,
    pub is_default: bool,
    pub falls_through: bool,
}

impl<'t> Arm<'t> {
    fn plain(condition: Option<&'t Tree>, body: &'t Tree, start: Option<i64>) -> Arm<'t> {
        Arm {
            condition,
            labels: None,
            body,
            start,
            is_default: false,
            falls_through: false,
        }
    }

    /// What decides whether the arm runs: its labels, else its condition.
    pub fn tests(&self) -> Vec<&'t Tree> {
        self.labels.map_or_else(
            || self.condition.into_iter().collect(),
            |labels| labels.iter().collect(),
        )
    }
}

pub struct Group<'t> {
    pub node: &'t Tree,
    pub is_statement: bool,
    pub kind: Kind,
    pub arms: Vec<Arm<'t>>,
    /// Whether one of the arms always runs.
    pub is_complete: bool,
}

fn else_if(node: &Tree) -> Option<&Tree> {
    only_statement(node.children.get(2)?).filter(|only| only.is("if"))
}

fn if_arms(node: &Tree) -> Vec<Arm<'_>> {
    let mut arms = Vec::new();
    let mut last = node;
    loop {
        let condition = last.child(0);
        arms.push(Arm::plain(Some(condition), last.child(1), condition.start));
        let Some(next) = else_if(last) else { break };
        last = next;
    }
    let otherwise = last.children.get(2).filter(|otherwise| otherwise.is("block"));
    arms.extend(otherwise.map(|body| Arm::plain(None, body, body.start)));
    arms
}

fn is_default(part: &Tree, labels: &[Tree]) -> bool {
    part.value_is("else")
        || labels
            .iter()
            .any(|label| label.is("none") || (label.is("statement") && label.children.is_empty()))
}

fn falls_through(group: &Tree, part: &Tree, body: &Tree) -> bool {
    let never = group.value_is("when") || group.value_is("select") || part.value_is("rule");
    !never && !is_jump(body.children.last())
}

fn switch_arms(node: &Tree) -> Vec<Arm<'_>> {
    let is_subjectless = node.value_is("when") && node.child(0).is("none");
    let parts = node.children.iter().skip(1);
    parts
        .filter(|part| matches!(part.value.as_deref(), Some("case" | "rule" | "else")))
        .map(|part| {
            let (body, labels) = part.children.split_last().expect("an arm without a body");
            Arm {
                condition: part.children.first().filter(|_| is_subjectless),
                labels: Some(if part.value_is("else") { &[] } else { labels }),
                body,
                start: part.start,
                is_default: is_default(part, labels),
                falls_through: falls_through(node, part, body),
            }
        })
        .collect()
}

fn is_switch(node: &Tree) -> bool {
    (node.is("statement") || node.is("expression"))
        && matches!(node.value.as_deref(), Some("switch" | "when" | "select"))
}

fn kind_of(node: &Tree) -> Option<Kind> {
    match &*node.kind {
        "if" => Some(Kind::If),
        "conditional" => Some(Kind::Ternary),
        _ if is_switch(node) => Some(if node.child(0).is("none") {
            Kind::When
        } else {
            Kind::Switch
        }),
        _ => None,
    }
}

fn arms_of(node: &Tree, kind: Kind) -> Vec<Arm<'_>> {
    match kind {
        Kind::If => if_arms(node),
        Kind::Ternary => [node.child(1), node.child(2)]
            .map(|body| Arm::plain(None, body, body.start))
            .into(),
        Kind::Switch | Kind::When => switch_arms(node),
    }
}

fn is_complete(kind: Kind, arms: &[Arm]) -> bool {
    match kind {
        Kind::If => arms.last().is_some_and(|arm| arm.condition.is_none()),
        Kind::Ternary => true,
        Kind::Switch | Kind::When => arms.iter().any(|arm| arm.is_default),
    }
}

/// The groups in the order of the source. An `else if` is an arm of the `if` before it, not a group.
pub fn branch_groups(tree: &Tree) -> Vec<Group<'_>> {
    let nodes = nodes(tree);
    let else_ifs: HashSet<_> = nodes
        .iter()
        .filter(|node| node.is("if"))
        .filter_map(|node| else_if(node))
        .map(Arc::as_ptr)
        .collect();
    let blocks = nodes.iter().filter(|node| node.is("block"));
    let statements: HashSet<_> = blocks.flat_map(|block| &block.children).map(Arc::as_ptr).collect();
    let groups = nodes.iter().filter(|node| !else_ifs.contains(&Arc::as_ptr(node)));
    groups
        .filter_map(|node| {
            let kind = kind_of(node)?;
            let arms = arms_of(node, kind);
            Some(Group {
                node,
                is_statement: statements.contains(&Arc::as_ptr(node)),
                kind,
                is_complete: is_complete(kind, &arms),
                arms,
            })
        })
        .collect()
}
