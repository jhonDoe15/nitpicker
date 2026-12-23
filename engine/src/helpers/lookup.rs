use super::row::{BodyShape, canonical};
use super::{Answer, Index, Reach, Row, Source, Visibility};
use crate::near::tree::{Node, Tree, contains, pre_order, same_tree};
use crate::near::units::Unit;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

const LONGEST: usize = 2;
const EFFECTS: &[&str] = &["call", "new", "assign", "update"];

#[derive(Serialize)]
pub struct Argument {
    pub parameter: String,
    pub text: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub pure: bool,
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

struct Pattern<'r> {
    row: &'r Row,
    statements: Vec<Tree>,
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
    if skipped || row.shape != BodyShape::Logic || !row.distinct || reads(&row.tree) + row.operations < 2 || statements.len() > LONGEST {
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

fn argument(name: &str, found: &Tree, types: &HashMap<String, String>) -> Argument {
    let effect = |node: &Tree| EFFECTS.contains(&&*node.kind);
    let kind = found.value.as_deref().filter(|_| found.is_bound()).and_then(|local| types.get(local)).cloned();
    Argument {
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
        .map(|(hole, name)| argument(name, &bindings.holes[&hole], &site.types))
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

fn anchor(node: &Node, first: Option<&Node>) -> u64 {
    let mut hasher = DefaultHasher::new();
    (&*node.kind, node.value.as_deref(), node.children.len()).hash(&mut hasher);
    first.map(|child| (&*child.kind, child.value.as_deref().filter(|_| !child.is_bound()))).hash(&mut hasher);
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

type Keyed<'p, 'r> = HashMap<u64, Vec<&'p Pattern<'r>>>;

struct Candidates<'p, 'r> {
    expressions: Keyed<'p, 'r>,
    statements: Keyed<'p, 'r>,
}

struct Patterns<'r> {
    all: Vec<Pattern<'r>>,
}

impl<'r> Patterns<'r> {
    fn needing(&self) -> HashMap<(u8, &str), Vec<usize>> {
        let needs: Vec<HashSet<(u8, &str)>> = self
            .all
            .iter()
            .map(|pattern| {
                let mut found = HashSet::new();
                pattern.statements.iter().for_each(|statement| atoms(statement, &mut found));
                found
            })
            .collect();
        let mut uses: HashMap<(u8, &str), usize> = HashMap::new();
        needs.iter().flatten().for_each(|atom| *uses.entry(*atom).or_default() += 1);
        let mut index: HashMap<(u8, &str), Vec<usize>> = HashMap::new();
        for (at, found) in needs.iter().enumerate() {
            if let Some(rarest) = found.iter().min_by_key(|atom| (uses[*atom], **atom)) {
                index.entry(*rarest).or_default().push(at);
            }
        }
        index
    }

    fn within(&self, tree: &Node, index: &HashMap<(u8, &str), Vec<usize>>) -> Candidates<'_, 'r> {
        let mut present = HashSet::new();
        atoms(tree, &mut present);
        let mut found = Candidates { expressions: HashMap::new(), statements: HashMap::new() };
        for pattern in present.iter().filter_map(|atom| index.get(atom)).flatten().map(|at| &self.all[*at]) {
            let head = &pattern.statements[0];
            let hole = |child: &&Tree| !(child.is_bound() && pattern.row.names.iter().any(|name| child.value_is(name)));
            let key = anchor(head, head.children.first().filter(hole).map(|child| &**child));
            let single = pattern.statements.len() == 1 && head.category() == "expression";
            let map = if single { &mut found.expressions } else { &mut found.statements };
            map.entry(key).or_default().push(pattern);
        }
        found
    }
}

fn found_at<'m, 'p, 'r>(map: &'m Keyed<'p, 'r>, node: &Node) -> impl Iterator<Item = &'p Pattern<'r>> + 'm {
    let first = node.children.first().map(|child| &**child);
    let keys = [Some(anchor(node, None)), first.map(|first| anchor(node, Some(first)))];
    keys.into_iter().flatten().filter_map(|key| map.get(&key)).flatten().copied()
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
