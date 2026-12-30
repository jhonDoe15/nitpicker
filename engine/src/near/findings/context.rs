//! What a node stands for where it sits, and which statements of two blocks pair up.
use crate::near::judge::align::{coarse_key, common_places};
use crate::near::keys::{EXACT, key_of};
use crate::near::tree::{Node, Tree};

#[derive(Clone, Copy, Default)]
pub(super) struct Context {
    pub(super) write: bool,
    pub(super) is_type: bool,
    pub(super) callee: bool,
}

impl Context {
    pub(super) fn of_child(node: &Node, at: usize) -> Self {
        let is_pattern_holder = matches!(node.value.as_deref(), Some("let_condition" | "match_pattern"));
        Self {
            write: match &*node.kind {
                "declare" | "parameter" | "foreach" => at == 1,
                "assign" | "update" => at == 0,
                "expression" => is_pattern_holder && at == 0,
                _ => false,
            },
            is_type: at == 0 && matches!(&*node.kind, "function" | "parameter" | "declare" | "foreach"),
            callee: at == 0 && node.is("call"),
        }
    }
}

/// The statements of two blocks that the same or a like statement pairs up, between the equal ones.
pub(super) fn statement_pairs(left: &[&Tree], right: &[&Tree]) -> Vec<(usize, usize)> {
    let keys = |list: &[&Tree]| list.iter().map(|node| key_of(node, &EXACT)).collect::<Vec<_>>();
    let mut anchors = common_places(&keys(left), &keys(right));
    anchors.push((left.len(), right.len()));
    let (mut pairs, mut from) = (Vec::new(), (0, 0));
    for anchor in anchors {
        let coarse = |list: &[&Tree]| list.iter().map(|node| coarse_key(node)).collect::<Vec<_>>();
        let found = common_places(&coarse(&left[from.0..anchor.0]), &coarse(&right[from.1..anchor.1]));
        pairs.extend(found.into_iter().map(|(i, j)| (i + from.0, j + from.1)));
        pairs.push(anchor);
        from = (anchor.0 + 1, anchor.1 + 1);
    }
    pairs
}
