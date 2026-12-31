//! Copies written once per type, which only generics over primitives could make one.
use super::Match;
use crate::near::findings::Hole;
use crate::near::tree::{Node, Tree, none};
use fancy_regex::Regex as Lookaround;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

static FAMILY_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:java|kts?|go)$").expect("pattern"));
static GENERIC_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:Object|any|[A-Z][0-9]?)(?:\[\])*(?:\.\.\.)?$").expect("pattern"));
static SEGMENT: LazyLock<Lookaround> =
    LazyLock::new(|| Lookaround::new(r"[A-Z]?[a-z]+[0-9]*|[A-Z]+(?![a-z])[0-9]*").expect("pattern"));
const TYPE_WORDS: [(&str, &str); 22] = [
    ("boolean", "boolean"),
    ("byte", "byte"),
    ("char", "char"),
    ("character", "char"),
    ("short", "short"),
    ("int", "int"),
    ("integer", "int"),
    ("long", "long"),
    ("float", "float"),
    ("double", "double"),
    ("int8", "int8"),
    ("int16", "int16"),
    ("int32", "int32"),
    ("int64", "int64"),
    ("uint", "uint"),
    ("uint8", "uint8"),
    ("uint16", "uint16"),
    ("uint32", "uint32"),
    ("uint64", "uint64"),
    ("float32", "float32"),
    ("float64", "float64"),
    ("rune", "rune"),
];

fn type_words(text: &str) -> BTreeSet<&'static str> {
    let of = |word: &str| {
        TYPE_WORDS
            .iter()
            .find(|(written, _)| *written == word)
            .map(|(_, known)| *known)
    };
    SEGMENT
        .find_iter(text)
        .filter_map(Result::ok)
        .filter_map(|segment| {
            let word = segment.as_str().to_lowercase();
            of(&word).or_else(|| of(word.strip_suffix('s').unwrap_or(&word)))
        })
        .collect()
}

fn node_text(node: &Node) -> &str {
    node.value.as_deref().or(node.text.as_deref()).unwrap_or("")
}

fn is_type_hole(left: &Node, right: &Node) -> bool {
    let leaf = |node: &Node| node.is("type") || node.children.is_empty();
    if !(leaf(left) && leaf(right)) {
        return false;
    }
    let (one, other) = (type_words(node_text(left)), type_words(node_text(right)));
    let family = |node: &Node, words: &BTreeSet<&str>| {
        !words.is_empty() || (node.is("type") && GENERIC_TYPE.is_match(node_text(node)))
    };
    let own = left.is("name") && right.is("name") && left.text.is_some() && left.text == right.text;
    ((family(left, &one) && family(right, &other)) || own) && one != other
}

fn is_size_hole(hole: &Hole) -> bool {
    let number = |node: &Node| {
        let converted = if node.is("expression") && node.value_is("cast") {
            node.children.get(1).map(|child| &**child)
        } else {
            Some(node)
        };
        converted.is_some_and(|node| node.is("literal") && node.literal.as_deref() == Some("number"))
    };
    number(&hole.left) && number(&hole.right)
}

fn split_path(file: &str) -> (&str, &str) {
    file.rsplit_once('/').unwrap_or((".", file))
}

fn signature_types(tree: &Tree) -> Vec<Tree> {
    let returned = tree.children.first().cloned().unwrap_or_else(none);
    let parameters = tree.children.get(1).map_or(&[][..], |list| &list.children[..]);
    std::iter::once(returned)
        .chain(
            parameters
                .iter()
                .map(|parameter| parameter.children.first().cloned().unwrap_or_else(none)),
        )
        .collect()
}

fn has_family_signature(here: &Tree, other: &Tree) -> bool {
    let (left, right) = (signature_types(here), signature_types(other));
    let differing: Vec<(&Tree, Tree)> = left
        .iter()
        .enumerate()
        .map(|(at, one)| (one, right.get(at).cloned().unwrap_or_else(none)))
        .filter(|(one, two)| one.value != two.value)
        .collect();
    left.len() == right.len() && !differing.is_empty() && differing.iter().all(|(one, two)| is_type_hole(one, two))
}

pub(super) fn is_type_specialized(found: &Match) -> bool {
    let finding = &found.finding;
    if !matches!(finding.verdict, "parameterizable" | "partial-run") {
        return false;
    }
    let [here, other] = found.pair.map(|side| side.unit);
    if ![here, other].iter().all(|unit| FAMILY_FILE.is_match(&unit.file)) {
        return false;
    }
    let (left, right) = (split_path(&here.file), split_path(&other.file));
    let sibling = left.0 == right.0 && [left.1, right.1].iter().all(|name| !type_words(name).is_empty());
    if here.file != other.file && !sibling {
        return false;
    }
    let holes = &finding.parameters;
    if finding.verdict == "partial-run" && holes.is_empty() {
        return has_family_signature(&here.tree, &other.tree);
    }
    holes.iter().any(|hole| is_type_hole(&hole.left, &hole.right))
        && holes
            .iter()
            .all(|hole| is_type_hole(&hole.left, &hole.right) || is_size_hole(hole))
}
