use super::Pattern;
use crate::near::tree::{Node, Tree};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

fn anchor(node: &Node, first: Option<&Node>) -> u64 {
    let mut hasher = DefaultHasher::new();
    (&*node.kind, node.value.as_deref(), node.children.len()).hash(&mut hasher);
    first
        .map(|child| (&*child.kind, child.value.as_deref().filter(|_| !child.is_bound())))
        .hash(&mut hasher);
    hasher.finish()
}

fn atoms<'t>(node: &'t Node, found: &mut HashSet<(u8, &'t str)>) {
    let kind = match &*node.kind {
        "name" if !node.is_bound() => Some(0),
        "literal" => Some(1),
        "member" => Some(2),
        _ => None,
    };
    found.extend(kind.zip(node.value.as_deref()));
    node.children.iter().for_each(|child| atoms(child, found));
}

pub type Candidates<'p, 'r> = HashMap<u64, Vec<&'p Pattern<'r>>>;

pub struct Patterns<'r> {
    pub all: Vec<Pattern<'r>>,
}

impl<'r> Patterns<'r> {
    pub fn needing(&self) -> HashMap<(u8, &str), Vec<usize>> {
        let needs: Vec<HashSet<(u8, &str)>> = self
            .all
            .iter()
            .map(|pattern| {
                let mut found = HashSet::new();
                atoms(&pattern.expression, &mut found);
                found
            })
            .collect();
        let mut uses: HashMap<(u8, &str), usize> = HashMap::new();
        needs
            .iter()
            .flatten()
            .for_each(|atom| *uses.entry(*atom).or_default() += 1);
        let mut index: HashMap<(u8, &str), Vec<usize>> = HashMap::new();
        for (at, found) in needs.iter().enumerate() {
            if let Some(rarest) = found.iter().min_by_key(|atom| (uses[*atom], **atom)) {
                index.entry(*rarest).or_default().push(at);
            }
        }
        index
    }

    pub fn within(&self, tree: &Node, index: &HashMap<(u8, &str), Vec<usize>>) -> Candidates<'_, 'r> {
        let mut present = HashSet::new();
        atoms(tree, &mut present);
        let mut found = Candidates::new();
        for pattern in present
            .iter()
            .filter_map(|atom| index.get(atom))
            .flatten()
            .map(|at| &self.all[*at])
        {
            let head = &pattern.expression;
            let hole = |child: &&Tree| !(child.is_bound() && pattern.row.names.iter().any(|name| child.value_is(name)));
            let key = anchor(head, head.children.first().filter(hole).map(|child| &**child));
            found.entry(key).or_default().push(pattern);
        }
        found
    }
}

pub fn found_at<'m, 'p, 'r>(map: &'m Candidates<'p, 'r>, node: &Node) -> impl Iterator<Item = &'p Pattern<'r>> + 'm {
    let first = node.children.first().map(|child| &**child);
    let keys = [Some(anchor(node, None)), first.map(|first| anchor(node, Some(first)))];
    keys.into_iter()
        .flatten()
        .filter_map(|key| map.get(&key))
        .flatten()
        .copied()
}
