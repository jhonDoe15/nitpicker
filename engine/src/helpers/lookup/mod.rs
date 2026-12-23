mod patterns;

use super::row::{BodyShape, canonical};
use super::{Answer, Index, Reach, Row, Source, Visibility};
use crate::near::tree::{Node, Tree, contains, pre_order, same_tree};
use crate::near::units::Unit;
use patterns::{Candidates, Patterns, found_at};
use serde::Serialize;
use std::collections::HashMap;

const LONGEST: usize = 2;
const EFFECTS: &[&str] = &["call", "new", "assign", "update"];

#[derive(Serialize)]
pub struct Argument {
    pub parameter: String,
    pub text: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub pure: bool,
    pub fits: Option<bool>,
}

#[derive(Serialize)]
pub struct Match {
    pub helper: String,
    pub file: String,
    pub line: i64,
    pub end: i64,
    pub arguments: Vec<Argument>,
    pub ordered: bool,
    pub callers: usize,
    #[serde(skip)]
    local: bool,
    #[serde(flatten)]
    pub answer: Answer,
}

pub struct Pattern<'r> {
    pub row: &'r Row,
    pub statements: Vec<Tree>,
    callers: usize,
}

#[derive(Default)]
struct Bindings {
    holes: HashMap<usize, Tree>,
    order: Vec<usize>,
    locals: HashMap<String, String>,
}

fn unify(pattern: &Tree, found: &Tree, names: &[String], bindings: &mut Bindings) -> bool {
    if pattern.is_bound() {
        let name = pattern.value.as_deref().unwrap_or_default();
        if let Some(hole) = names.iter().position(|parameter| parameter == name) {
            if found.category() != "expression" {
                return false;
            }
            bindings.order.push(hole);
            return match bindings.holes.get(&hole) {
                Some(bound) => same_tree(bound, found),
                None => {
                    bindings.holes.insert(hole, found.clone());
                    true
                }
            };
        }
        let Some(other) = found.value.as_deref().filter(|_| found.is_bound()) else { return false };
        return bindings.locals.entry(name.to_string()).or_insert_with(|| other.to_string()) == other;
    }
    pattern.kind == found.kind
        && pattern.value == found.value
        && pattern.literal == found.literal
        && pattern.children.len() == found.children.len()
        && pattern.children.iter().zip(&found.children).all(|(one, other)| unify(one, other, names, bindings))
}

fn callers(index: &Index, row: &Row) -> usize {
    let exported = row.exported_as.iter().map(|name| format!("{}#{name}", row.file));
    let spelled: Vec<String> = match (index.language.as_str(), &row.owner) {
        ("typescript", _) => exported.collect(),
        ("java", Some(owner)) => {
            vec![format!("{}.{}(", owner.rsplit('.').next().unwrap_or(owner), row.name)]
        }
        _ => vec![format!("{}(", row.name)],
    };
    let calls = |source: &&Source| match index.language.as_str() {
        "typescript" => source.origins.values().any(|origin| spelled.contains(origin)),
        _ => spelled.iter().any(|call| source.text.contains(call.as_str())),
    };
    index.sources.iter().filter(|source| source.file != row.file).filter(calls).count()
}

fn reads(node: &Node) -> usize {
    let callee = usize::from(node.is("call"));
    let own = usize::from(node.is("member"));
    let below: usize = node
        .children
        .iter()
        .enumerate()
        .map(|(at, child)| reads(child) - usize::from(at < callee && child.is("member")))
        .sum();
    own + below
}

fn pattern<'r>(index: &Index, row: &'r Row) -> Option<Pattern<'r>> {
    let skipped = row.traits.test || row.traits.generated || row.traits.identity || row.traits.instance;
    let statements = &row.tree.children;
    if skipped
        || row.shape != BodyShape::Logic
        || !row.distinct
        || reads(&row.tree) + row.operations < 2
        || statements.len() > LONGEST
    {
        return None;
    }
    let statements = match statements.as_slice() {
        [only] if only.is("return") || only.is("evaluate") => vec![only.child(0).clone()],
        other => other.to_vec(),
    };
    Some(Pattern { row, statements, callers: callers(index, row) })
}

fn declared_types(tree: &Tree) -> HashMap<String, String> {
    let mut nodes = Vec::new();
    pre_order(tree, &mut nodes);
    nodes
        .iter()
        .filter(|node| (node.is("parameter") || node.is("declare")) && node.children.len() > 1)
        .filter_map(|node| Some((node.child(1).value.as_ref()?, node.child(0).value.as_ref()?)))
        .map(|(name, kind)| (name.to_string(), kind.to_string()))
        .collect()
}

fn argument(name: &str, expected: Option<&String>, found: &Tree, types: &HashMap<String, String>) -> Argument {
    let effect = |node: &Tree| EFFECTS.contains(&&*node.kind);
    let kind = found.value.as_deref().filter(|_| found.is_bound()).and_then(|local| types.get(local)).cloned();
    let fits = expected.zip(kind.as_ref()).map(|(expected, kind)| expected == kind);
    Argument {
        fits,
        parameter: name.to_string(),
        text: found.text.as_ref().or(found.value.as_ref()).map(|text| text.to_string()),
        kind,
        pure: !contains(found, &effect, &|_| false),
    }
}

struct Site<'a> {
    source: &'a Source,
    types: HashMap<String, String>,
}

fn try_at(site: &Site, window: &[Tree], pattern: &Pattern, reach: &Reach) -> Option<Match> {
    let mut bindings = Bindings::default();
    let names = &pattern.row.names;
    let all = pattern.statements.iter().zip(window).all(|(one, other)| unify(one, other, names, &mut bindings));
    if !all || bindings.holes.len() != names.len() {
        return None;
    }
    let arguments = names
        .iter()
        .enumerate()
        .map(|(hole, name)| {
            let expected = pattern.row.parameters.get(hole).and_then(Option::as_ref);
            argument(name, expected, &bindings.holes[&hole], &site.types)
        })
        .collect();
    let ordered = bindings.order.iter().copied().eq(0..names.len());
    let first: &Node = &window[0];
    let last: &Node = &window[window.len() - 1];
    Some(Match {
        helper: pattern.row.id.clone(),
        file: site.source.file.clone(),
        line: first.start?,
        end: last.end?,
        arguments,
        ordered,
        callers: pattern.callers,
        local: pattern.row.visibility != Visibility::Public,
        answer: reach.ask(&site.source.file, pattern.row),
    })
}

fn search(site: &Site, node: &Tree, patterns: &Candidates, reach: &Reach, found: &mut Vec<Match>) {
    for pattern in found_at(&patterns.expressions, node) {
        found.extend(try_at(site, std::slice::from_ref(node), pattern, reach));
    }
    if node.is("block") {
        for (at, head) in node.children.iter().enumerate() {
            for pattern in found_at(&patterns.statements, head) {
                let window = node.children.get(at..at + pattern.statements.len());
                found.extend(window.and_then(|window| try_at(site, window, pattern, reach)));
            }
        }
    }
    for child in &node.children {
        search(site, child, patterns, reach, found);
    }
}

pub fn matches(index: &Index, rows: &[Row], reach: &Reach) -> Vec<Match> {
    let patterns = Patterns { all: rows.iter().filter_map(|row| pattern(index, row)).collect() };
    let needing = patterns.needing();
    let keys: HashMap<&str, &str> = rows.iter().map(|row| (row.id.as_str(), row.key.as_str())).collect();
    let mut found = Vec::new();
    for source in &index.sources {
        let units = source.units.iter().map(|(unit, declared)| (unit, Some(declared.unit.as_str())));
        for (unit, label) in units.chain(source.others.iter().map(|unit: &Unit| (unit, None))) {
            let Some(tree) = canonical(source, unit) else { continue };
            let own = label.map(|label| format!("{}#{label}", source.file));
            let site = Site { source, types: declared_types(&tree) };
            let mut here = Vec::new();
            search(&site, &tree, &patterns.within(&tree, &needing), reach, &mut here);
            let body = own.as_deref().and_then(|own| keys.get(own));
            here.retain(|one| own.as_ref() != Some(&one.helper) && body != keys.get(one.helper.as_str()));
            found.append(&mut here);
        }
    }
    let body = |one: &Match| keys.get(one.helper.as_str()).copied();
    let refused = |one: &Match| !matches!(one.answer, Answer::Yes { .. });
    found.sort_by(|left, right| {
        let place = (&left.file, left.line, left.end, body(left));
        place
            .cmp(&(&right.file, right.line, right.end, body(right)))
            .then_with(|| (refused(left), right.callers, left.local).cmp(&(refused(right), left.callers, right.local)))
            .then_with(|| left.helper.cmp(&right.helper))
    });
    found.dedup_by(|next, kept| {
        (&next.file, next.line, next.end, body(next)) == (&kept.file, kept.line, kept.end, body(kept))
    });
    found
}
