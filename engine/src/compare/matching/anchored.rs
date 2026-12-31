//! Findings that moved: by the anchor or move key their analyzer gives, or by a message that names what was renamed.
use super::Pair;
use crate::compare::flow::{Context, Entry};
use crate::compare::keys::{Map, names, normalize};
use crate::compare::request::Finding;
use crate::engine::collation::locale_compare;
use regex::Regex;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::LazyLock;

fn place<'f>(finding: &'f Finding, renames: &'f Map) -> [String; 2] {
    let normalized = normalize(&finding.path);
    let path = renames.get(normalized.as_ref()).map_or(normalized.as_ref(), String::as_str);
    [finding.tool.clone(), path.to_string()]
}

fn json(parts: &[&str]) -> String {
    serde_json::to_string(parts).expect("json")
}

fn anchor_keys(finding: &Finding, renames: &Map) -> Vec<String> {
    let [tool, path] = place(finding, renames);
    let anchor = finding.anchor.as_ref().expect("anchored");
    std::iter::once(&anchor.key)
        .chain(&anchor.other_keys)
        .map(|key| json(&[&tool, &path, &finding.rule, &finding.classification, key]))
        .collect()
}

fn symbol_key(finding: &Finding, renames: &Map) -> String {
    let [tool, path] = place(finding, renames);
    serde_json::to_string(&(tool, path, &finding.symbol)).expect("json")
}

fn symbols(findings: &[Finding], renames: &Map) -> HashSet<String> {
    (findings.iter())
        .filter(|finding| finding.symbol.is_some())
        .map(|finding| symbol_key(finding, renames))
        .collect()
}

fn line(finding: &Finding) -> i64 {
    finding.line().unwrap_or(0)
}

fn by_line(left: &Finding, right: &Finding) -> std::cmp::Ordering {
    line(left).cmp(&line(right)).then_with(|| locale_compare(&left.identity, &right.identity))
}

fn can_move(context: &Context, finding: &Finding) -> bool {
    let Some(anchor) = &finding.anchor else { return false };
    let touch = context.touch.as_ref();
    let inserted = touch.is_some_and(|touch| {
        touch.is_on_inserted_line(finding) && !touch.is_on_lone_inserted_line(finding)
    });
    if inserted {
        return false;
    }
    !anchor.require_unchanged_line
        || touch.is_some_and(|touch| touch.is_on_unchanged_line(finding) && touch.is_below_change(finding))
}

pub fn matches(context: &Context, head: &[Entry], base: &[usize]) -> Vec<Pair> {
    let (renames, none) = (&context.moves.files, Map::new());
    let base_symbols = symbols(context.base, renames);
    let head_symbols = symbols(context.head, &none);
    let mut anchored: Vec<usize> =
        base.iter().copied().filter(|at| context.base[*at].anchor.is_some()).collect();
    anchored.sort_by(|a, b| by_line(&context.base[*a], &context.base[*b]));
    let mut by_anchor: HashMap<String, Vec<usize>> = HashMap::new();
    for at in anchored {
        for key in anchor_keys(&context.base[at], renames) {
            by_anchor.entry(key).or_default().push(at);
        }
    }
    let mut moving: Vec<&Entry> =
        head.iter().filter(|entry| can_move(context, &context.head[entry.head])).collect();
    moving.sort_by(|a, b| by_line(&context.head[a.head], &context.head[b.head]));
    let mut taken = HashSet::new();
    let mut pairs = Vec::new();
    for entry in moving {
        let finding = &context.head[entry.head];
        let same_symbol = |at: usize| {
            let before = &context.base[at];
            !finding.anchor.as_ref().expect("anchored").require_unchanged_line
                || finding.symbol.is_none()
                || before.symbol.is_none()
                || !(base_symbols.contains(&symbol_key(finding, &none))
                    || head_symbols.contains(&symbol_key(before, renames)))
        };
        let found = (anchor_keys(finding, &none).iter())
            .filter_map(|key| by_anchor.get(key))
            .flatten()
            .copied()
            .find(|&at| !taken.contains(&at) && same_symbol(at));
        if let Some(at) = found {
            taken.insert(at);
            pairs.push(Pair { head: entry.clone(), base: at });
        }
    }
    pairs
}

fn queued(keys: impl Iterator<Item = (usize, Option<String>)>) -> HashMap<String, VecDeque<usize>> {
    let mut queues: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (at, key) in keys {
        if let Some(key) = key {
            queues.entry(key).or_default().push_back(at);
        }
    }
    queues
}

fn move_key(finding: &Finding) -> Option<String> {
    let key = finding.anchor.as_ref()?.move_key.as_ref()?;
    Some(json(&[&finding.tool, &finding.rule, &finding.classification, key]))
}

pub fn moved(context: &Context, head: Vec<Entry>, base: &[usize]) -> Vec<Pair> {
    let mut queues = queued(base.iter().map(|&at| (at, move_key(&context.base[at]))));
    head.into_iter()
        .filter_map(|entry| {
            let key = move_key(&context.head[entry.head])?;
            let base = queues.get_mut(&key)?.pop_front()?;
            Some(Pair { head: entry, base })
        })
        .collect()
}

fn without_line_numbers(message: &str) -> String {
    static REFERENCE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?-u:\b)line '?[0-9]+'?").expect("pattern"));
    REFERENCE.replace_all(message, "line").into_owned()
}

fn message_key(finding: &Finding, path: &str, message: &str) -> String {
    json(&[&finding.tool, &finding.rule, &finding.classification, path, &without_line_numbers(message)])
}

pub fn moved_messages(context: &Context, mut head: Vec<Entry>, base: &[usize]) -> Vec<Pair> {
    let moves = &context.moves;
    if moves.names.is_empty() {
        return Vec::new();
    }
    let mut ordered = base.to_vec();
    ordered.sort_by_key(|at| line(&context.base[*at]));
    let none = Map::new();
    let mut queues = queued(ordered.into_iter().map(|at| {
        let finding = &context.base[at];
        let message = names::remap_qualified(&finding.message, &moves.names, &none);
        let renamed = message != finding.message;
        let normalized = normalize(&finding.path);
        let path = moves.files.get(normalized.as_ref()).map_or(normalized.as_ref(), String::as_str);
        (at, renamed.then(|| message_key(finding, path, &message)))
    }));
    head.sort_by_key(|entry| line(&context.head[entry.head]));
    head.into_iter()
        .filter_map(|entry| {
            let finding = &context.head[entry.head];
            let key = message_key(finding, &normalize(&finding.path), &entry.message);
            let base = queues.get_mut(&key)?.pop_front()?;
            Some(Pair { head: entry, base })
        })
        .collect()
}
