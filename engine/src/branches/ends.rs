//! Statements that every arm starts or ends with and that can move out of the arms.
use super::Function;
use super::arms::{Group, Kind};
use super::names::{branch_key, declared_names, local_names};
use crate::near::canonical::effects::{escaping_names, is_pure};
use crate::near::tree::{Text, Tree, make};
use crate::near::walk::nodes;
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub enum End {
    Start,
    End,
}

impl End {
    pub fn name(self) -> &'static str {
        match self {
            End::Start => "start",
            End::End => "end",
        }
    }

    fn of(self, statements: &[Tree], count: usize) -> &[Tree] {
        match self {
            End::Start => &statements[..count],
            End::End => &statements[statements.len() - count..],
        }
    }
}

pub struct SharedEnd {
    pub end: End,
    pub count: usize,
}

const MAX_SHARED: usize = 8;

fn nodes_in(statements: &[Tree]) -> Vec<&Tree> {
    statements.iter().flat_map(nodes).collect()
}

fn shared_count(arms: &[(&Tree, HashSet<Text>)], end: End) -> usize {
    let lengths = arms.iter().map(|(arm, _)| arm.children.len());
    let shortest = lengths.min().unwrap_or(0).min(MAX_SHARED);
    let is_shared = |count: usize| {
        let mut keys = arms.iter().map(|(arm, local)| {
            let statements = end.of(&arm.children, count).to_vec();
            branch_key(&Arc::new(make("block", statements)), local)
        });
        let first = keys.next();
        keys.all(|key| Some(&key) == first.as_ref())
    };
    (1..=shortest).take_while(|count| is_shared(*count)).count()
}

fn written_names<'t>(head: &[&'t Tree]) -> HashSet<Option<&'t Text>> {
    let targets = head.iter().filter_map(|node| match &*node.kind {
        "assign" | "update" => Some(node.child(0)),
        "declare" => Some(node.child(1)),
        _ => None,
    });
    let names = targets.flat_map(nodes).filter(|node| node.is("name"));
    names.map(|name| name.value.as_ref()).collect()
}

fn calls_out(nodes: &[&Tree]) -> bool {
    nodes
        .iter()
        .any(|node| node.is("new") || (node.is("call") && !is_pure(node)))
}

fn is_head_movable(group: &Group, head: &[Tree], function: &Function) -> bool {
    let tests: Vec<&Tree> = group.arms.iter().flat_map(|arm| arm.tests()).collect();
    if !tests.iter().all(|test| is_pure(test)) {
        return false;
    }
    let names = tests.into_iter().flat_map(nodes).filter(|node| node.is("name"));
    let read: Vec<&Tree> = names.collect();
    let head = nodes_in(head);
    let written = written_names(&head);
    if read
        .iter()
        .any(|name| !name.is_bound() || written.contains(&name.value.as_ref()))
    {
        return false;
    }
    let escapes = || {
        let escaping = escaping_names(function.tree);
        read.iter()
            .filter_map(|name| name.value.as_ref())
            .any(|name| function.addressed.contains(name) || escaping.contains(&Some(name.clone())))
    };
    !(calls_out(&head) && escapes())
}

fn is_tail_movable(arms: &[(&Tree, HashSet<Text>)], count: usize) -> bool {
    arms.iter().all(|(arm, _)| {
        let (before, tail) = arm.children.split_at(arm.children.len() - count);
        let declared = declared_names(nodes_in(before));
        let mut names = nodes_in(tail).into_iter().filter(|node| node.is("name"));
        !names.any(|name| name.value.as_ref().is_some_and(|value| declared.contains(value)))
    })
}

fn is_movable_group(group: &Group) -> bool {
    let has_statements = |body: &Tree| body.is("block") && !body.children.is_empty();
    matches!(group.kind, Kind::If | Kind::When)
        && group.is_complete
        && group.is_statement
        && group.arms.len() > 1
        && group.arms.iter().all(|arm| has_statements(arm.body))
}

/// What every arm of the group starts and ends with.
pub fn shared_ends(group: &Group, function: &Function) -> Vec<SharedEnd> {
    if !is_movable_group(group) {
        return Vec::new();
    }
    let arms: Vec<(&Tree, HashSet<Text>)> = group.arms.iter().map(|arm| (arm.body, local_names(arm.body))).collect();
    let mut ends = Vec::new();
    let head = shared_count(&arms, End::Start);
    if head > 0 && is_head_movable(group, End::Start.of(&arms[0].0.children, head), function) {
        ends.push(SharedEnd {
            end: End::Start,
            count: head,
        });
    }
    let tail = shared_count(&arms, End::End);
    if tail > 0 && is_tail_movable(&arms, tail) {
        ends.push(SharedEnd {
            end: End::End,
            count: tail,
        });
    }
    ends
}
