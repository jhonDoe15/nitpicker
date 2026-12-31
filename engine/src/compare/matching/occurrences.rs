//! Findings of one file that share everything but their number: paired by the line they were on.
use crate::compare::flow::Context;
use crate::compare::keys::{Moves, normalize};
use crate::compare::lines::{LineMap, Side};
use crate::compare::request::Finding;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const MAX_NEAREST: usize = 250_000;

#[derive(Default)]
struct Group {
    base: Vec<usize>,
    head: Vec<usize>,
}

fn stem(identity: &str) -> String {
    static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new("#[0-9]+$").expect("pattern"));
    static COUNTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("([|:]occurrence:)[0-9]+").expect("pattern"));
    COUNTED.replace(&NUMBERED.replace(identity, ""), "${1}").into_owned()
}

fn stemmed(finding: &Finding) -> Finding {
    let mut named = finding.clone();
    named.identity = stem(&finding.identity);
    named
}

fn groups(context: &Context) -> Vec<Group> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<Group> = Vec::new();
    let mut group = |key: String, groups: &mut Vec<Group>| {
        *at.entry(key).or_insert_with(|| {
            groups.push(Group::default());
            groups.len() - 1
        })
    };
    for (index, finding) in context.base.iter().enumerate() {
        let found = group(context.moves.key(&stemmed(finding)), &mut groups);
        groups[found].base.push(index);
    }
    for (index, finding) in context.head.iter().enumerate() {
        let found = group(Moves::unmoved_key(&stemmed(finding)), &mut groups);
        groups[found].head.push(index);
    }
    groups
}

fn position(finding: &Finding) -> i64 {
    finding.line().expect("positioned")
}

fn from_column(finding: &Finding, other: &Finding) -> i64 {
    other.column().and(finding.column()).filter(|column| *column > 0).map_or(0, |column| column - 1)
}

struct File<'c> {
    path: &'c str,
    lines: LineMap,
}

fn is_twin(context: &Context, file: &File, head: &Finding, base: &Finding) -> bool {
    file.lines.is_outside_hunks(position(base), Side::Base)
        && context.touch.as_ref().is_some_and(|touch| {
            touch.same_text(
                file.path,
                (position(head), from_column(head, base)),
                (position(base), from_column(base, head)),
            )
        })
}

type Occupied = HashSet<(String, String, i64)>;

fn is_new_on_unchanged_line(
    context: &Context,
    file: &File,
    head: &Finding,
    occupied: &Occupied,
    legacy: &[usize],
) -> bool {
    let line = position(head);
    let changed = context.touch.as_ref().and_then(|touch| touch.file(file.path));
    changed.is_some_and(|changed| !changed.added)
        && file.lines.is_outside_hunks(line, Side::Head)
        && !file.lines.base_line_of(line).is_some_and(|base| {
            occupied.contains(&(head.tool.clone(), normalize(&head.path).into_owned(), base))
        })
        && legacy.iter().any(|&base| is_twin(context, file, head, &context.base[base]))
}

/// The pairs of a group, head to base: by the line a head finding was on, else by the nearest.
fn pairs_of(context: &Context, group: &Group, file: &File, occupied: &Occupied) -> HashMap<usize, usize> {
    let mut pairs = HashMap::new();
    let mut taken = HashSet::new();
    let mut by_line: HashMap<i64, Vec<usize>> = HashMap::new();
    for &base in &group.base {
        by_line.entry(position(&context.base[base])).or_default().push(base);
    }
    for &head in &group.head {
        let line = file.lines.base_line_of(position(&context.head[head]));
        let found = line
            .and_then(|line| by_line.get(&line))
            .and_then(|all| all.iter().copied().find(|base| !taken.contains(base)));
        if let Some(base) = found {
            pairs.insert(head, base);
            taken.insert(base);
        }
    }
    let legacy: Vec<usize> = group.base.iter().copied().filter(|base| !taken.contains(base)).collect();
    let mut heads: Vec<usize> = (group.head.iter().copied())
        .filter(|&head| {
            !pairs.contains_key(&head)
                && !is_new_on_unchanged_line(context, file, &context.head[head], occupied, &legacy)
        })
        .collect();
    let mut bases: Vec<(usize, i64)> = (legacy.iter())
        .map(|&base| (base, file.lines.head_line_of(position(&context.base[base]))))
        .collect();
    let line_of = |head: usize| position(&context.head[head]);
    let candidates: Vec<(usize, usize)> = if heads.len() * bases.len() > MAX_NEAREST {
        bases.sort_by_key(|(_, line)| *line);
        heads.sort_by_key(|&head| line_of(head));
        heads.iter().copied().zip(bases.iter().map(|(base, _)| *base)).collect()
    } else {
        let mut near: Vec<(i64, usize, usize)> = (heads.iter())
            .flat_map(|&head| {
                bases.iter().map(move |&(base, line)| ((line_of(head) - line).abs(), head, base))
            })
            .collect();
        near.sort_by_key(|(distance, ..)| *distance);
        near.into_iter().map(|(_, head, base)| (head, base)).collect()
    };
    for (head, base) in candidates {
        if !pairs.contains_key(&head) && !taken.contains(&base) {
            pairs.insert(head, base);
            taken.insert(base);
        }
    }
    pairs
}

/// The keys of the head findings that share their group with base ones: the base key of the one each pairs with.
pub fn paired_keys(context: &Context) -> HashMap<usize, String> {
    let occupied: Occupied = (context.base.iter())
        .filter_map(|finding| {
            let line = finding.line()?;
            let path = normalize(&finding.path);
            let moved = context.moves.files.get(path.as_ref()).cloned().unwrap_or_else(|| path.into_owned());
            Some((finding.tool.clone(), normalize(&moved).into_owned(), line))
        })
        .collect();
    let mut keys = HashMap::new();
    for group in groups(context) {
        let positioned = group.base.iter().all(|&at| context.base[at].line().is_some())
            && group.head.iter().all(|&at| context.head[at].line().is_some());
        if group.head.is_empty() || group.base.is_empty() || !positioned {
            continue;
        }
        let path = context.head[group.head[0]].path.as_str();
        let changed = context.touch.as_ref().and_then(|touch| touch.file(path));
        let file = File { path, lines: LineMap::of(changed) };
        let pairs = pairs_of(context, &group, &file, &occupied);
        for &head in &group.head {
            let key = match pairs.get(&head) {
                Some(&base) => context.moves.key(&context.base[base]),
                None => {
                    let mut unpaired = context.head[head].clone();
                    unpaired.identity.push_str("\0unpaired");
                    Moves::unmoved_key(&unpaired)
                }
            };
            keys.insert(head, key);
        }
    }
    keys
}
