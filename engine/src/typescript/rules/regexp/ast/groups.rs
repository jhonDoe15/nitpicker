//! Backreferences resolved to their capturing groups, as regexpp resolves them once the pattern is read.
use super::{Kind, Pattern};

/// Fills `resolved` of every backreference; `None` when one names no group.
pub fn resolve(pattern: &mut Pattern) -> Option<()> {
    let groups: Vec<usize> = (0..pattern.nodes.len())
        .filter(|at| pattern.nodes[*at].kind == Kind::CapturingGroup)
        .collect();
    for at in 0..pattern.nodes.len() {
        if pattern.nodes[at].kind != Kind::Backreference {
            continue;
        }
        let resolved: Vec<usize> = match pattern.nodes[at].name.clone() {
            Some(name) => groups
                .iter()
                .copied()
                .filter(|group| pattern.nodes[*group].name.as_deref() == Some(name.as_str()))
                .collect(),
            None => groups
                .get((pattern.nodes[at].value as usize).checked_sub(1)?)
                .copied()
                .into_iter()
                .collect(),
        };
        if resolved.is_empty() {
            return None;
        }
        pattern.nodes[at].resolved = resolved;
    }
    Some(())
}
