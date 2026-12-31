use super::Sources;
use super::parse::{Hunk, Side};
use crate::source_align;
use crate::source_text::{Language, Line, Sides, lines, moved_lines};
use std::collections::{HashMap, HashSet};

const MAX_TOKEN_EDITS: usize = 1000;
const MAX_HUNK_TOKENS: usize = 50_000;

pub struct Alignment {
    pub changed: HashSet<usize>,
    pub carried: Vec<(usize, usize)>,
}

fn span(side: &Side) -> std::ops::Range<usize> {
    side.start..side.start + side.count
}

fn line_tokens<'a>(lines: &'a [Option<Line>], side: &Side, moved: &HashSet<usize>) -> Vec<(&'a str, usize)> {
    let mut found = Vec::new();
    for number in span(side).filter(|number| !moved.contains(number)) {
        if let Some(Some(line)) = lines.get(number) {
            found.extend(line.tokens.iter().map(|text| (text.as_str(), number)));
        }
    }
    found
}

type Node = (bool, usize);

fn root_of(parent: &mut HashMap<Node, Node>, node: Node) -> Node {
    let mut root = node;
    while let Some(next) = parent.get(&root) {
        root = *next;
    }
    let mut at = node;
    while at != root {
        at = parent.insert(at, root).unwrap_or(root);
    }
    root
}

fn outcome(pairs: &[(usize, usize)], removed: &[(&str, usize)], added: &[(&str, usize)]) -> Alignment {
    let mut parent = HashMap::new();
    for (one, other) in pairs {
        let left = root_of(&mut parent, (false, removed[*one].1));
        let right = root_of(&mut parent, (true, added[*other].1));
        if left != right {
            parent.insert(left, right);
        }
    }
    let matched_removed: HashSet<usize> = pairs.iter().map(|pair| pair.0).collect();
    let matched_added: HashSet<usize> = pairs.iter().map(|pair| pair.1).collect();
    let mut dirty = HashSet::new();
    for (side, tokens, matched) in [(false, removed, &matched_removed), (true, added, &matched_added)] {
        for (index, token) in tokens.iter().enumerate() {
            if !matched.contains(&index) {
                dirty.insert(root_of(&mut parent, (side, token.1)));
            }
        }
    }
    let changed: HashSet<usize> = added
        .iter()
        .map(|token| token.1)
        .filter(|line| dirty.contains(&root_of(&mut parent, (true, *line))))
        .collect();
    let mut seen = HashSet::new();
    let carried = pairs
        .iter()
        .map(|(one, other)| (added[*other].1, removed[*one].1))
        .filter(|(line, _)| !changed.contains(line) && seen.insert(*line))
        .collect();
    Alignment { changed, carried }
}

fn hunk_alignment(hunk: &Hunk, sides: &Sides, moved: (&HashSet<usize>, &HashSet<usize>)) -> Alignment {
    let removed = line_tokens(sides.base, &hunk.base, moved.0);
    let added = line_tokens(sides.head, &hunk.head, moved.1);
    let pairs = match removed.len() + added.len() > MAX_HUNK_TOKENS {
        true => None,
        false => source_align::sequences(&removed, &added, MAX_TOKEN_EDITS),
    };
    match pairs {
        Some(pairs) => outcome(&pairs, &removed, &added),
        None => Alignment {
            changed: span(&hunk.head).collect(),
            carried: Vec::new(),
        },
    }
}

fn anchor(hunks: &[Hunk], line: usize) -> i64 {
    let before = hunks
        .iter()
        .filter(|hunk| hunk.base.start + hunk.base.count.max(1) - 1 < line);
    let shift: i64 = before.map(|hunk| hunk.head.count as i64 - hunk.base.count as i64).sum();
    line as i64 + shift
}

pub fn hunks(hunks: &[Hunk], language: Language, sources: &Sources) -> Option<Alignment> {
    if hunks.iter().any(|hunk| !hunk.complete) {
        return None;
    }
    let base = lines(sources.base.as_deref()?, language)?;
    let head = lines(sources.head.as_deref()?, language)?;
    let in_base: HashSet<usize> = hunks.iter().flat_map(|hunk| span(&hunk.base)).collect();
    let in_head: HashSet<usize> = hunks.iter().flat_map(|hunk| span(&hunk.head)).collect();
    let sides = Sides {
        base: &base,
        head: &head,
        in_base: &in_base,
        in_head: &in_head,
    };
    let moved = moved_lines(&sides, |line| anchor(hunks, line));
    let moved_base: HashSet<usize> = moved.iter().map(|pair| pair.1).collect();
    let moved_head: HashSet<usize> = moved.iter().map(|pair| pair.0).collect();
    let mut found = Alignment {
        changed: HashSet::new(),
        carried: moved,
    };
    for hunk in hunks {
        let outcome = hunk_alignment(hunk, &sides, (&moved_base, &moved_head));
        found.changed.extend(outcome.changed);
        found.carried.extend(outcome.carried);
    }
    found.carried.sort_by_key(|pair| pair.0);
    Some(found)
}
