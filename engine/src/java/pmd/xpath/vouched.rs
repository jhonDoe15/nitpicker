//! The vouched set: what the parity-tested rules use of the XPath machinery, which is all the engine is proven on.
//! A rule sent with `vouch: true` that uses anything outside it is handed back to PMD (see `rules/running.rs`).
//! `vouched.txt` is written by `NP_UPDATE_VOUCHED=1 cargo test --release --test pmd_vouched` from what the parity
//! cases use, recorded with `--debug xpath-vouched-out`; one fact per line: `fn name/arity`, `node Name`,
//! `attr Node@Attribute`, `image Node` (a node type whose image a `{0}` message printed).
use super::eval::Seen;
use super::parse::{Axis, Expr, Test};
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
        Expr::Step(axis, Test::Named(name), _) if *axis != Axis::Attribute => {
            facts.nodes.insert(name.to_string());
        }
        Expr::Call(name, arguments) => {
            facts.functions.insert(format!("{name}/{}", arguments.len()));
        }
        Expr::Reference(name, arity) => {
            facts.functions.insert(format!("{name}/{arity}"));
        }
        _ => {}
    }
    for part in expr.parts() {
        used(part, facts);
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
