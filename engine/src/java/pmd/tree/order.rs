//! The nodes of a built tree in document order.
use super::{PNode, ROOT};

/// Renumbers the nodes so that their index is their place in document order.
pub fn ordered(nodes: Vec<PNode>) -> (Vec<PNode>, Vec<u32>) {
    let mut order: Vec<u32> = Vec::with_capacity(nodes.len());
    let mut stack: Vec<u32> = (0..nodes.len() as u32)
        .rev()
        .filter(|id| nodes[*id as usize].parent == ROOT)
        .collect();
    while let Some(id) = stack.pop() {
        order.push(id);
        stack.extend(nodes[id as usize].children.iter().rev());
    }
    let mut renamed = vec![ROOT; nodes.len()];
    for (new, old) in order.iter().enumerate() {
        renamed[*old as usize] = new as u32;
    }
    let mut slots: Vec<Option<PNode>> = nodes.into_iter().map(Some).collect();
    let mut sorted: Vec<PNode> = Vec::with_capacity(order.len());
    for old in &order {
        let Some(mut node) = slots[*old as usize].take() else {
            continue;
        };
        if node.parent != ROOT {
            node.parent = renamed[node.parent as usize];
        }
        for kid in &mut node.children {
            *kid = renamed[*kid as usize];
        }
        sorted.push(node);
    }
    let mut last: Vec<u32> = (0..sorted.len() as u32).collect();
    for id in (0..sorted.len()).rev() {
        if let Some(kid) = sorted[id].children.last() {
            last[id] = last[*kid as usize];
        }
    }
    (sorted, last)
}
