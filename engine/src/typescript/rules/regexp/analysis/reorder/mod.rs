//! `canReorder` of regexp-ast-analysis: whether alternatives of one parent can be put in any order without changing
//! what the pattern matches, from the classes of alternatives that can start alike (`getDeterminismEqClasses`).
mod prefix;

use super::cache::Analysis;
use super::chars::CharSet;
use super::matches_backward;
use crate::typescript::rules::regexp::ast::{Id, Kind};
pub use prefix::Thrown;

fn union_find_root(parents: &mut [usize], at: usize) -> usize {
    let mut root = at;
    while parents[root] != root {
        root = parents[root];
    }
    parents[at] = root;
    root
}

/// `mergeOverlappingSets` of the prefixes at one index: those whose characters there overlap, joined.
fn merged(prefixes: &[(Vec<CharSet>, Id)], index: usize) -> Vec<Vec<(Vec<CharSet>, Id)>> {
    let mut parents: Vec<usize> = (0..prefixes.len()).collect();
    for one in 0..prefixes.len() {
        for other in 0..one {
            if !prefixes[one].0[index].is_disjoint_with(&prefixes[other].0[index]) {
                let (a, b) = (union_find_root(&mut parents, one), union_find_root(&mut parents, other));
                parents[a.max(b)] = a.min(b);
            }
        }
    }
    let mut groups: Vec<(usize, Vec<(Vec<CharSet>, Id)>)> = Vec::new();
    for (at, prefix) in prefixes.iter().enumerate() {
        let root = union_find_root(&mut parents, at);
        match groups.iter_mut().find(|(known, _)| *known == root) {
            Some((_, group)) => group.push(prefix.clone()),
            None => groups.push((root, vec![prefix.clone()])),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

fn subdivide(class: Vec<(Vec<CharSet>, Id)>, index: usize, out: &mut Vec<Vec<Id>>) {
    if class.len() < 2 || class.iter().any(|(chars, _)| index >= chars.len()) {
        out.push(class.into_iter().map(|(_, id)| id).collect());
        return;
    }
    for group in merged(&class, index) {
        subdivide(group, index + 1, out);
    }
}

impl Analysis<'_> {
    /// `getDeterminismEqClasses` in one direction.
    fn determinism_classes(&self, slice: &[Id], backward: bool) -> Result<Vec<Vec<Id>>, Thrown> {
        let mut prefixes = Vec::new();
        for alternative in slice {
            let mut chars = self.longest_prefix(*alternative, backward)?;
            while chars.last().is_some_and(CharSet::is_all) {
                chars.pop();
            }
            prefixes.push((chars, *alternative));
        }
        let mut out = Vec::new();
        subdivide(prefixes, 0, &mut out);
        Ok(out)
    }

    fn has_capturing_group(&self, id: Id) -> bool {
        self.pattern.has_descendant(id, Kind::CapturingGroup)
    }

    /// `canReorder(alternatives, flags)`; `Thrown` where the analysis throws.
    pub fn can_reorder(&self, alternatives: &[Id]) -> Result<bool, Thrown> {
        let mut target: Vec<Id> = Vec::new();
        for alternative in alternatives {
            if !target.contains(alternative) {
                target.push(*alternative);
            }
        }
        if target.len() < 2 {
            return Ok(true);
        }
        let Some(parent) = self.pattern.parent(target[0]) else {
            return Ok(true);
        };
        let siblings = self.pattern.children(parent);
        let (mut min, mut max) = (target.len(), 0);
        for (index, sibling) in siblings.iter().enumerate() {
            if target.contains(sibling) {
                min = min.min(index);
                max = max.max(index);
            }
        }
        let slice: Vec<Id> = siblings.get(min..=max).map(<[Id]>::to_vec).unwrap_or_default();
        let backward = slice
            .first()
            .is_some_and(|first| matches_backward(self.pattern, *first));
        let classes = self.determinism_classes(&slice, backward)?;
        if !self.can_reorder_groups(&target, &slice, &classes) {
            return Ok(false);
        }
        for class in &classes {
            if class.len() < 2 || class.iter().all(|alternative| !target.contains(alternative)) {
                continue;
            }
            let (low, high) = self.length_range_of(class);
            if !(low == high || self.by_consumed_chars(class, backward)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `canReorderCapturingGroups`.
    fn can_reorder_groups(&self, target: &[Id], slice: &[Id], classes: &[Vec<Id>]) -> bool {
        let (mut in_target, mut outside) = (0, 0);
        for alternative in slice {
            if self.has_capturing_group(*alternative) {
                if target.contains(alternative) {
                    in_target += 1;
                } else {
                    outside += 1;
                }
            }
        }
        if in_target > 1 || (in_target == 1 && outside != 0) {
            return false;
        }
        if outside != 0 {
            return classes.iter().all(|class| {
                !class.iter().any(|at| self.has_capturing_group(*at))
                    || class.iter().all(|alternative| !target.contains(alternative))
            });
        }
        if in_target != 0 {
            return classes
                .iter()
                .all(|class| class.len() < 2 || !class.iter().any(|at| self.has_capturing_group(*at)));
        }
        true
    }

    /// `canReorderBasedOnConsumedChars`.
    fn by_consumed_chars(&self, class: &[Id], backward: bool) -> bool {
        let lists: Vec<Vec<Id>> = class
            .iter()
            .map(|alternative| self.pattern.children(*alternative).to_vec())
            .collect();
        let (left, rest) = self.pure_char_prefix(lists, false);
        let (right, rest) = self.pure_char_prefix(rest, true);
        let consumed = rest.iter().flatten().fold(self.empty(), |union, element| {
            union.union(&self.consumed_chars(*element).0)
        });
        let suffix = if backward { &left } else { &right };
        if suffix.iter().any(|chars| chars.is_disjoint_with(&consumed)) {
            return true;
        }
        let Some(parent) = self.pattern.parent(class[0]) else {
            return false;
        };
        if matches!(self.pattern.node(parent).kind, Kind::Pattern | Kind::Assertion(_)) {
            return false;
        }
        self.first_char_after(parent, backward).char.is_disjoint_with(&consumed)
    }

    /// `factorOutCommonPrefix`: the characters every list starts with alike, and the lists without them.
    fn pure_char_prefix(&self, lists: Vec<Vec<Id>>, backward: bool) -> (Vec<CharSet>, Vec<Vec<Id>>) {
        let mut prefix: Vec<CharSet> = Vec::new();
        'outer: for index in 0.. {
            let mut char: Option<CharSet> = None;
            for elements in &lists {
                if index >= elements.len() {
                    break 'outer;
                }
                let element = elements[if backward { elements.len() - 1 - index } else { index }];
                let kind = self.pattern.node(element).kind;
                if !matches!(
                    kind,
                    Kind::Character | Kind::CharacterClass | Kind::CharacterSet(_) | Kind::ExpressionCharacterClass
                ) {
                    break 'outer;
                }
                let set = self.set(element);
                if !set.words.is_empty() {
                    break 'outer;
                }
                match &char {
                    None => char = Some(set.chars.clone()),
                    Some(known) if *known != set.chars => break 'outer,
                    Some(_) => {}
                }
            }
            match char {
                Some(char) => prefix.push(char),
                None => break,
            }
        }
        let count = prefix.len();
        let rest = lists
            .into_iter()
            .map(|elements| {
                if backward {
                    elements[..elements.len() - count].to_vec()
                } else {
                    elements[count..].to_vec()
                }
            })
            .collect();
        (prefix, rest)
    }
}
