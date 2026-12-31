//! Findings whose tokens differ in one that names nothing stable: a generated id, a random word or a number.
use crate::compare::flow::{Context, Entry};
use crate::compare::keys::normalize;
use crate::compare::request::Finding;
use crate::engine::collation::locale_compare;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const MIN_TOKENS: usize = 3;
const MAX_VISITS: usize = 2_000_000;

#[derive(Clone, Copy, PartialEq)]
enum Opaque {
    Identifier,
    Random,
    Plain,
    Number,
}

fn partners(kind: Opaque) -> &'static [Opaque] {
    use Opaque::{Identifier, Number, Plain, Random};
    match kind {
        Identifier => &[Identifier, Random, Plain, Number],
        Random => &[Identifier, Random, Plain],
        Plain => &[Identifier, Random],
        Number => &[Identifier],
    }
}

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("pattern")
}

fn class_of(token: &str) -> Option<Opaque> {
    static EDGES: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$"));
    static GLUED: LazyLock<Regex> = LazyLock::new(|| pattern(r"[\p{L}\p{N}]<[a-z]+>|<[a-z]+>[\p{L}\p{N}]"));
    static PLAIN: LazyLock<Regex> = LazyLock::new(|| pattern("^[a-z0-9]{5,}$"));
    static CONSONANTS: LazyLock<Regex> = LazyLock::new(|| pattern("[b-df-hj-np-tv-z]{4}"));
    if token.contains('`') {
        return None;
    }
    if token.contains("<id>") || GLUED.is_match(token) {
        return Some(Opaque::Identifier);
    }
    if token.contains("<n>") {
        return Some(Opaque::Number);
    }
    let core = EDGES.replace_all(token, "");
    if !PLAIN.is_match(&core) {
        return None;
    }
    let vowels = core.bytes().filter(|byte| b"aeiou".contains(byte)).count();
    let letter_and_digit =
        core.bytes().any(|byte| byte.is_ascii_digit()) && core.bytes().any(|byte| byte.is_ascii_lowercase());
    let random = CONSONANTS.is_match(&core) || letter_and_digit || (vowels as f64 / core.len() as f64) < 0.2;
    Some(if random { Opaque::Random } else { Opaque::Plain })
}

fn tokens(finding: &Finding) -> Option<&[String]> {
    finding.tokens.as_deref().filter(|tokens| tokens.len() >= MIN_TOKENS)
}

fn group_of(finding: &Finding, renames: Option<&HashMap<String, String>>) -> String {
    let normalized = normalize(&finding.path);
    let path = renames
        .and_then(|renames| renames.get(normalized.as_ref()))
        .map_or(normalized.as_ref(), String::as_str);
    serde_json::to_string(&[finding.tool.as_str(), &finding.rule, path, &finding.classification]).expect("json")
}

fn pattern_of(tokens: &[String], at: usize) -> String {
    let mut masked: Vec<&str> = tokens.iter().map(String::as_str).collect();
    masked[at] = "\0";
    serde_json::to_string(&masked).expect("json")
}

fn whole(group: &str, tokens: &[String]) -> String {
    format!("{group}\0{}", serde_json::to_string(tokens).expect("json"))
}

type Index = HashMap<String, Vec<usize>>;

fn index_of(context: &Context, base: &[usize]) -> Index {
    let mut ordered: Vec<usize> = base.to_vec();
    ordered.sort_by(|a, b| locale_compare(&context.base[*a].identity, &context.base[*b].identity));
    let mut index = Index::new();
    for at in ordered {
        let finding = &context.base[at];
        let Some(tokens) = tokens(finding) else { continue };
        let group = group_of(finding, Some(&context.moves.files));
        index.entry(whole(&group, tokens)).or_default().push(at);
        for (place, token) in tokens.iter().enumerate() {
            if let Some(kind) = class_of(token) {
                let key = format!("{group}\0{}\0{}", pattern_of(tokens, place), kind as u8);
                index.entry(key).or_default().push(at);
            }
        }
    }
    index
}

fn neighbours(finding: &Finding, index: &Index) -> Vec<usize> {
    let tokens = tokens(finding).expect("tokenized");
    let group = group_of(finding, None);
    let mut keys = vec![whole(&group, tokens)];
    for (place, token) in tokens.iter().enumerate() {
        if let Some(kind) = class_of(token) {
            let masked = pattern_of(tokens, place);
            keys.extend(partners(kind).iter().map(|partner| format!("{group}\0{masked}\0{}", *partner as u8)));
        }
    }
    let mut seen = HashSet::new();
    (keys.iter().filter_map(|key| index.get(key)).flatten().copied())
        .filter(|at| seen.insert(*at))
        .collect()
}

struct State<'c, 'r> {
    context: &'c Context<'r>,
    index: Index,
    /// Each matched base finding with its head finding.
    owner: HashMap<usize, usize>,
    visited: HashSet<usize>,
    over_budget: bool,
}

type Route = Vec<(usize, usize)>;

impl State<'_, '_> {
    /// Looks for a path that gives `start` a base finding, moving others on to theirs.
    fn augment(&mut self, start: usize) -> bool {
        let mut reached = HashSet::new();
        let mut pending: Vec<(usize, Route)> = vec![(start, Vec::new())];
        let mut visits = 0;
        let mut at = 0;
        while at < pending.len() {
            let (head, route) = (pending[at].0, std::mem::take(&mut pending[at].1));
            at += 1;
            let neighbours = neighbours(&self.context.head[head], &self.index);
            visits += neighbours.len();
            self.over_budget |= visits > MAX_VISITS;
            for base in neighbours {
                if self.visited.contains(&base) || !reached.insert(base) {
                    continue;
                }
                let mut found = vec![(base, head)];
                found.extend_from_slice(&route);
                let Some(&owner) = self.owner.get(&base) else {
                    self.owner.extend(found);
                    return true;
                };
                if !self.over_budget {
                    pending.push((owner, found));
                }
            }
        }
        self.visited.extend(reached);
        false
    }
}

pub struct Matched {
    pub head: HashSet<usize>,
    pub base: HashSet<usize>,
}

pub fn matches(context: &Context, head: &[Entry], base: &[usize]) -> Matched {
    let mut state = State {
        context,
        index: index_of(context, base),
        owner: HashMap::new(),
        visited: HashSet::new(),
        over_budget: false,
    };
    let mut ordered: Vec<usize> =
        head.iter().map(|entry| entry.head).filter(|at| tokens(&context.head[*at]).is_some()).collect();
    ordered.sort_by(|a, b| locale_compare(&context.head[*a].identity, &context.head[*b].identity));
    for at in ordered {
        if state.augment(at) {
            state.visited.clear();
        }
    }
    Matched {
        head: state.owner.values().copied().collect(),
        base: state.owner.keys().copied().collect(),
    }
}
