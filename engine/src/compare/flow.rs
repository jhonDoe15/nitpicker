//! The order in which findings are matched: exact identity, then similar, moved, renamed and copied ones, then what a
//! ratchet holds.
use super::keys::Moves;
use super::lines::touched::Touch;
use super::matching::{self, Pair};
use super::request::{Finding, Request};
use super::{notices, ratchet};
use crate::engine::collation::locale_compare;
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// A head finding with what matching changed in it.
#[derive(Clone)]
pub struct Entry {
    pub head: usize,
    pub message: String,
    pub advice: Option<Advice>,
    pub held_at: Option<f64>,
    pub classification: Option<&'static str>,
    pub modified: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advice {
    pub message: String,
    pub allowed_form: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
    i: usize,
    /// Where matching reworded the finding.
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    advice: Option<Advice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    held_at_base: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    classification: Option<&'static str>,
}

#[derive(Serialize)]
pub struct Compared {
    new: Vec<Patch>,
    unchanged: Vec<Patch>,
    changed: Vec<(Patch, usize)>,
    resolved: Vec<usize>,
}

#[derive(Default)]
pub struct Present {
    pub new: Vec<Entry>,
    pub unchanged: Vec<Entry>,
    changed: Vec<(Entry, usize)>,
    without_base: HashSet<usize>,
}

impl Present {
    pub fn is_without_base(&self, entry: &Entry) -> bool {
        !entry.modified && self.without_base.contains(&entry.head)
    }
}

pub struct Context<'r> {
    pub base: &'r [Finding],
    pub head: &'r [Finding],
    pub moves: Moves,
    pub touch: Option<Touch<'r>>,
    unknown: HashSet<usize>,
}

pub fn entry(context: &Context, head: usize) -> Entry {
    Entry {
        head,
        message: context.head[head].message.clone(),
        advice: None,
        held_at: None,
        classification: None,
        modified: false,
    }
}

impl Context<'_> {
    pub fn held_on_touched_line(&self, head: usize) -> bool {
        self.touch
            .as_ref()
            .is_some_and(|touch| touch.is_held(head, &self.head[head]))
    }
}

fn patch(context: &Context, entry: Entry) -> Patch {
    Patch {
        i: entry.head,
        message: (entry.message != context.head[entry.head].message).then_some(entry.message),
        advice: entry.advice,
        held_at_base: entry.held_at,
        classification: entry.classification,
    }
}

pub fn compare(request: &Request) -> Result<Compared, String> {
    let context = Context {
        base: &request.base,
        head: &request.head,
        moves: Moves::of(request),
        touch: request.touched.as_ref().map(Touch::of),
        unknown: request.unknown.iter().copied().collect(),
    };
    let (mut present, matched_base, exact) = classify_all(&context)?;
    let without_exact: Vec<usize> = exact.into_iter().filter(|at| !matched_base.contains(at)).collect();
    let remaining = matching::similar_and_renamed(&context, &mut present, without_exact);
    let (unmatched, grown) = matching::anchored_and_moved(&context, &mut present, remaining);
    let held = ratchet::hold(&context, std::mem::take(&mut present.new), &unmatched);
    let mut advised = ratchet::growth_advice(&context, held.new);
    advised.extend(grown);
    notices::untouched_causes(&context, &mut advised);
    notices::missing_reports(&context, &mut advised);
    present.unchanged.extend(held.held);
    let resolved = unmatched.into_iter().filter(|at| !held.matched_base.contains(at));
    Ok(sorted(&context, advised, present, resolved.collect()))
}

/// The head entries by bucket, the base findings with the identity of a head one, and the base findings in order.
fn classify_all(context: &Context) -> Result<(Present, HashSet<usize>, Vec<usize>), String> {
    let head_keys = matching::occurrences::paired_keys(context);
    let mut base_by_key: HashMap<String, usize> = HashMap::new();
    let mut order = Vec::new();
    for (at, finding) in context.base.iter().enumerate() {
        let key = context.moves.key(finding);
        if base_by_key.insert(key, at).is_some() {
            return Err(duplicate("base", finding));
        }
        order.push(at);
    }
    let mut seen = HashSet::new();
    let mut present = Present::default();
    let mut matched = HashSet::new();
    for (at, finding) in context.head.iter().enumerate() {
        let key = head_keys.get(&at).cloned().unwrap_or_else(|| Moves::unmoved_key(finding));
        let base = base_by_key.get(&key).copied();
        if !seen.insert(key) {
            return Err(duplicate("head", finding));
        }
        match base {
            Some(base) => {
                matched.insert(base);
            }
            None => {
                present.without_base.insert(at);
            }
        }
        classify(context, &mut present, entry(context, at), base, false);
    }
    Ok((present, matched, order))
}

fn duplicate(snapshot: &str, finding: &Finding) -> String {
    format!(
        "{snapshot} analyzer output contains duplicate stable identity for {}/{} at {}",
        finding.tool, finding.rule, finding.path
    )
}

/// Puts a head entry in its bucket, against the base finding it matches.
pub fn classify(
    context: &Context,
    present: &mut Present,
    mut entry: Entry,
    base: Option<usize>,
    settled: bool,
) {
    let finding = &context.head[entry.head];
    let Some(at) = base else {
        let unknown = context.unknown.contains(&entry.head)
            && !context.touch.as_ref().is_some_and(|touch| touch.changed_by_diff(finding));
        if unknown {
            present.unchanged.push(entry);
        } else {
            present.new.push(entry);
        }
        return;
    };
    let base = &context.base[at];
    if metric_changed(base, finding) {
        present.changed.push((entry, at));
    } else if context.held_on_touched_line(entry.head) {
        let touch = context.touch.as_ref().expect("held on a touched line");
        if let Some(message) = touch.edited_message(finding, &entry.message) {
            entry.message = message;
            entry.modified = true;
        }
        present.new.push(entry);
    } else {
        if let (true, Some(_), Some(ratchet)) = (settled, &finding.ratchet, &base.ratchet) {
            entry.held_at = Some(ratchet.value);
            entry.modified = true;
        }
        present.unchanged.push(entry);
    }
}

fn metric_changed(base: &Finding, head: &Finding) -> bool {
    base.classification == "descriptive"
        && head.classification == "descriptive"
        && matches!((&base.metric, &head.metric), (Some(before), Some(after))
            if before.name == after.name && before.value != after.value)
}

/// Takes the heads of the pairs out of the new findings and classifies each against its base.
pub fn settle(
    context: &Context,
    present: &mut Present,
    pairs: Vec<Pair>,
    base: Vec<usize>,
) -> (Vec<usize>, Vec<Entry>) {
    let moved: HashSet<(usize, bool)> = pairs.iter().map(|pair| (pair.head.head, pair.head.modified)).collect();
    present.new.retain(|entry| !moved.contains(&(entry.head, entry.modified)));
    let mut grown = Vec::new();
    let moved_base: HashSet<usize> = pairs.iter().map(|pair| pair.base).collect();
    for pair in pairs {
        let head = &context.head[pair.head.head];
        let was = context.base[pair.base].ratchet.as_ref();
        match (&head.ratchet, was) {
            (Some(now), Some(was)) if now.value > was.value => {
                grown.push(ratchet::worse(context, pair.head, was.value));
            }
            _ => classify(context, present, pair.head, Some(pair.base), true),
        }
    }
    let unmatched = base.into_iter().filter(|at| !moved_base.contains(at)).collect();
    (unmatched, grown)
}

fn display_order(left: &Finding, right: &Finding) -> Ordering {
    locale_compare(&left.tool, &right.tool)
        .then_with(|| locale_compare(&left.path, &right.path))
        .then_with(|| locale_compare(&left.rule, &right.rule))
        .then_with(|| locale_compare(&left.identity, &right.identity))
}

fn sorted(context: &Context, mut new: Vec<Entry>, mut present: Present, mut resolved: Vec<usize>) -> Compared {
    let by_head = |left: &Entry, right: &Entry| display_order(&context.head[left.head], &context.head[right.head]);
    new.sort_by(by_head);
    present.unchanged.sort_by(by_head);
    present.changed.sort_by(|(left, _), (right, _)| by_head(left, right));
    resolved.sort_by(|left, right| display_order(&context.base[*left], &context.base[*right]));
    Compared {
        new: new.into_iter().map(|entry| patch(context, entry)).collect(),
        unchanged: present.unchanged.into_iter().map(|entry| patch(context, entry)).collect(),
        changed: present.changed.into_iter().map(|(entry, base)| (patch(context, entry), base)).collect(),
        resolved,
    }
}
