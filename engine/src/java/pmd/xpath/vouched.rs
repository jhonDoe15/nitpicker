//! The vouched set: what the parity-tested rules use of the XPath machinery, which is all the engine is proven on.
//! A rule sent with `vouch: true` that uses anything outside it is handed back to PMD (see `rules.rs`).
//! `vouched.txt` is written by `NP_UPDATE_VOUCHED=1 cargo test --release --test pmd_vouched` from what the parity
//! cases use, recorded with `--debug xpath-vouched-out`; one fact per line: `fn name/arity`, `node Name`,
//! `attr Node@Attribute`, `image Node` (a node type whose image a `{0}` message printed).
use super::eval::Seen;
use super::parse::{Axis, Expr, Key, Test};
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Facts {
    pub functions: BTreeSet<String>,
    pub nodes: BTreeSet<String>,
    pub pairs: BTreeSet<String>,
    pub images: BTreeSet<String>,
}

impl Facts {
    pub fn parse(text: &str) -> Facts {
        let mut facts = Facts::default();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
            let into = match kind {
                "fn" => &mut facts.functions,
                "node" => &mut facts.nodes,
                "attr" => &mut facts.pairs,
                _ => &mut facts.images,
            };
            into.insert(rest.to_string());
        }
        facts
    }

    pub fn text(&self) -> String {
        let lines = |kind: &str, set: &BTreeSet<String>| {
            set.iter().map(|entry| format!("{kind} {entry}\n")).collect::<String>()
        };
        [
            lines("fn", &self.functions),
            lines("node", &self.nodes),
            lines("attr", &self.pairs),
            lines("image", &self.images),
        ]
        .concat()
    }

    pub fn merge(&mut self, other: Facts) {
        self.functions.extend(other.functions);
        self.nodes.extend(other.nodes);
        self.pairs.extend(other.pairs);
        self.images.extend(other.images);
    }

    /// What a run-time recording adds: the attribute pairs a query asked for.
    pub fn take(&mut self, seen: &Seen) {
        self.pairs
            .extend(seen.pairs.iter().map(|(node, attribute)| format!("{node}@{attribute}")));
    }
}

/// The set the engine is proven on, from `vouched.txt`.
pub fn set() -> &'static Facts {
    static SET: OnceLock<Facts> = OnceLock::new();
    SET.get_or_init(|| Facts::parse(include_str!("vouched.txt")))
}

/// The functions and element names a query uses, read off its syntax tree.
pub fn used(expr: &Expr, facts: &mut Facts) {
    match expr {
        Expr::Step(axis, test, predicates) => {
            if let (false, Test::Named(name)) = (*axis == Axis::Attribute, test) {
                facts.nodes.insert(name.to_string());
            }
            predicates.iter().for_each(|predicate| used(predicate, facts));
        }
        Expr::Call(name, arguments) => {
            facts.functions.insert(format!("{name}/{}", arguments.len()));
            for argument in arguments {
                used(argument, facts);
            }
        }
        Expr::Reference(name, arity) => {
            facts.functions.insert(format!("{name}/{arity}"));
        }
        Expr::Dynamic(base, arguments) => {
            used(base, facts);
            for argument in arguments {
                used(argument, facts);
            }
        }
        Expr::Inline(lambda) => used(&lambda.body, facts),
        Expr::Map(entries) => entries.iter().for_each(|(key, value)| {
            used(key, facts);
            used(value, facts);
        }),
        Expr::Lookup(base, key) => {
            used(base, facts);
            used_key(key, facts);
        }
        Expr::OwnLookup(key) => used_key(key, facts),
        Expr::Path(left, right)
        | Expr::Filter(left, right)
        | Expr::For(_, left, right)
        | Expr::Or(left, right)
        | Expr::And(left, right)
        | Expr::General(_, left, right)
        | Expr::Single(_, left, right)
        | Expr::Nodes(_, left, right)
        | Expr::Concat(left, right)
        | Expr::Range(left, right)
        | Expr::Math(_, left, right)
        | Expr::Sets(_, left, right)
        | Expr::Each(left, right)
        | Expr::Quantified(_, _, left, right) => {
            used(left, facts);
            used(right, facts);
        }
        Expr::Let(_, value, body, _) => {
            used(value, facts);
            used(body, facts);
        }
        Expr::If(test, then, otherwise) => {
            used(test, facts);
            used(then, facts);
            used(otherwise, facts);
        }
        Expr::Negate(inner) => used(inner, facts),
        Expr::Sequence(parts) | Expr::Array(parts) => parts.iter().for_each(|part| used(part, facts)),
        Expr::Whole(_)
        | Expr::Real(_)
        | Expr::Text(_)
        | Expr::Fixed(_)
        | Expr::Variable(_)
        | Expr::Context
        | Expr::Root => {}
    }
}

fn used_key(key: &Key, facts: &mut Facts) {
    if let Key::Computed(inner) = key {
        used(inner, facts);
    }
}

/// The first thing of a query's static facts that the vouched set lacks.
pub fn outside(facts: &Facts) -> Option<String> {
    let vouched = set();
    facts
        .functions
        .iter()
        .find(|function| !vouched.functions.contains(*function))
        .map(|function| format!("function {function}"))
        .or_else(|| {
            facts
                .nodes
                .iter()
                .find(|node| !vouched.nodes.contains(*node))
                .map(|node| format!("element {node}"))
        })
}

/// The first run-time fact of one rule on one file that the vouched set lacks: an attribute pair, `@*`,
/// or the image of a node type.
pub fn outside_seen(seen: &Seen, images: &BTreeSet<String>) -> Option<String> {
    let vouched = set();
    if let Some(reason) = &seen.regex {
        return Some(reason.clone());
    }
    if seen.wild {
        return Some("every attribute (@*)".to_string());
    }
    seen.pairs
        .iter()
        .map(|(node, attribute)| format!("{node}@{attribute}"))
        .find(|pair| !vouched.pairs.contains(pair))
        .map(|pair| format!("attribute {pair}"))
        .or_else(|| {
            images
                .iter()
                .find(|node| !vouched.images.contains(*node))
                .map(|node| format!("image of {node}"))
        })
}

/// Why a regular expression of a vouched rule is not the engine's to answer: it uses syntax only XPath has
/// (character-class subtraction `-[`, `\i` `\I` `\c` `\C`, `\p{Is..}` block names), which the regex crate reads
/// differently or rejects. A fixed check, not a recordable fact. `q` (literal) patterns have no syntax.
pub fn regex_outside(pattern: &str, flags: &str) -> Option<String> {
    if flags.contains('q') {
        return None;
    }
    let chars: Vec<char> = pattern.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let only = match (chars[at], chars.get(at + 1)) {
            ('\\', Some('i' | 'I' | 'c' | 'C')) => true,
            ('\\', Some('p' | 'P')) => chars[at + 2..].starts_with(&['{', 'I', 's']),
            ('-', Some('[')) => true,
            _ => false,
        };
        if only {
            return Some(format!("regular expression syntax of XPath only: {pattern}"));
        }
        at += if chars[at] == '\\' { 2 } else { 1 };
    }
    None
}
