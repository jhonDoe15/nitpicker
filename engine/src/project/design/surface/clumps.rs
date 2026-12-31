//! `data-clump`: the same typed parameters travelling together through several functions.
use crate::project::by_code_units;
use crate::project::design::facts::{Callable, Type, TypeKind};
use crate::project::design::index::{Index, by_place, grouped, listed, quoted};
use crate::project::rows::Row;
use regex::Regex;
use rustc_hash::FxHashSet;
use std::cmp::Reverse;
use std::sync::LazyLock;

pub const RULE: &str = "data-clump";
const SIZE: usize = 3;
const LEAST_SITES: usize = 3;
const LEAST_MODULES: usize = 2;
const MOST_PARAMS: usize = 8;
const NUMERIC_TYPES: [&str; 36] = [
    "number",
    "bigint",
    "int",
    "long",
    "short",
    "byte",
    "float",
    "double",
    "complex",
    "Int",
    "Long",
    "Short",
    "Byte",
    "Float",
    "Double",
    "UInt",
    "ULong",
    "UShort",
    "UByte",
    "Integer",
    "Number",
    "int8",
    "int16",
    "int32",
    "int64",
    "uint",
    "uint8",
    "uint16",
    "uint32",
    "uint64",
    "uintptr",
    "float32",
    "float64",
    "complex64",
    "complex128",
    "rune",
];
const COORDINATE_NAMES: [&str; 27] = [
    "x", "y", "z", "w", "r", "g", "b", "a", "h", "s", "l", "v", "i", "j", "k", "n", "m", "lat", "lng", "lon", "alt",
    "width", "height", "depth", "dx", "dy", "dz",
];
const TEXT_TYPES: [&str; 3] = ["string", "str", "String"];

fn pattern(text: &str) -> Regex {
    Regex::new(&format!("(?i)^(?:{text})$")).expect("a pattern")
}

static SCANNED_TEXT: LazyLock<Regex> =
    LazyLock::new(|| pattern("text|source|code|content|contents|input|haystack|str"));
static SCAN_DELIMITER: LazyLock<Regex> =
    LazyLock::new(|| pattern("pair|open|close|opener|closer|brackets?|delimiters?|separator|quote|needle"));
static SCAN_POSITION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        "(?:open|close|start|end|from|to|begin)(?:Index|Offset|_index|_offset)?",
        "|index|offset|pos|position|at|cursor"
    ))
});

/// A function with its typed parameters, each as `<name>: <type>`.
struct Site<'f> {
    callable: &'f Callable,
    keys: Vec<String>,
}

struct Clump<'s, 'f> {
    keys: Vec<&'s str>,
    support: Vec<&'s Site<'f>>,
}

fn parameter_keys(callable: &Callable) -> Vec<String> {
    let mut keys: Vec<String> = (callable.params.iter().take(MOST_PARAMS))
        .filter(|param| param.name != "_" && !param.variadic && !param.pattern)
        .filter_map(|param| Some(format!("{}: {}", param.name, param.kind.as_ref()?)))
        .collect();
    keys.sort_by(|left, right| by_code_units(left, right));
    keys
}

/// The name of a key and its type up to the next `: `.
fn parts(key: &str) -> (&str, &str) {
    let mut parts = key.split(": ");
    (parts.next().unwrap_or_default(), parts.next().unwrap_or_default())
}

fn is_numeric(kind: &str) -> bool {
    NUMERIC_TYPES.contains(&kind)
}

/// Whether the parameters are a point, a colour or another set of numbers that mathematics names.
fn is_numeric_kernel(keys: &[&str]) -> bool {
    keys.iter().all(|key| {
        let (name, kind) = parts(key);
        is_numeric(kind) && COORDINATE_NAMES.contains(&name.to_lowercase().as_str())
    })
}

/// Whether the parameters are a text and places in it.
fn is_text_scan(keys: &[&str]) -> bool {
    let (texts, others): (Vec<_>, Vec<_>) = (keys.iter())
        .map(|key| parts(key))
        .partition(|(_, kind)| TEXT_TYPES.contains(kind));
    !others.is_empty()
        && (others.iter()).all(|(name, kind)| is_numeric(kind) && SCAN_POSITION.is_match(name))
        && texts.iter().any(|(name, _)| SCANNED_TEXT.is_match(name))
        && (texts.iter()).all(|(name, _)| SCANNED_TEXT.is_match(name) || SCAN_DELIMITER.is_match(name))
}

fn triples(keys: &[String]) -> Vec<[&str; SIZE]> {
    let mut found = Vec::new();
    for (first, a) in keys.iter().enumerate() {
        for (second, b) in keys.iter().enumerate().skip(first + 1) {
            found.extend(keys[second + 1..].iter().map(|c| [a.as_str(), b, c]));
        }
    }
    found
}

/// The widest sets of parameters that all functions with the same three have in common, wider ones first.
fn candidates<'s>(sites: &'s [Site]) -> Vec<Vec<&'s str>> {
    let triples = sites
        .iter()
        .flat_map(|site| triples(&site.keys).into_iter().map(move |triple| (triple, site)));
    let mut seen = FxHashSet::default();
    let mut sets: Vec<Vec<&str>> = Vec::new();
    for group in grouped(triples) {
        let keys = group[0].keys.iter();
        let shared: Vec<&str> = keys
            .filter(|key| group.iter().all(|site| site.keys.contains(key)))
            .map(String::as_str)
            .collect();
        if seen.insert(shared.clone()) {
            sets.push(shared);
        }
    }
    sets.sort_by_key(|keys| Reverse(keys.len()));
    sets
}

/// The type that already has just these fields.
fn existing_owner<'f>(keys: &[&str], index: &Index<'f>) -> Option<&'f Type> {
    (index.types.iter().copied()).find(|item| {
        let fields: FxHashSet<&str> = item.fields.iter().map(|field| field.name.as_str()).collect();
        matches!(item.kind, TypeKind::Data | TypeKind::Class)
            && item.supertypes.is_empty()
            && fields.len() == keys.len()
            && keys.iter().all(|key| fields.contains(parts(key).0))
    })
}

fn row(Clump { keys, mut support }: Clump, index: &Index) -> Row {
    support.sort_by(|left, right| {
        by_place(
            (&left.callable.file, left.callable.line),
            (&right.callable.file, right.callable.line),
        )
    });
    let sites: Vec<String> = support.iter().map(|site| index.site(site.callable)).collect();
    let owner = match existing_owner(&keys, index) {
        Some(owner) => format!("Use {}, which already has these fields,", owner.name),
        None => "Give them one value type that owns their rules".to_string(),
    };
    let message = format!(
        "The parameters {} travel together through {} functions: {}. {owner} and pass that instead.",
        quoted(&keys),
        sites.len(),
        listed(&sites),
    );
    let first = support[0].callable;
    Row::enforceable(RULE, &first.file, keys.join(", "), message).line(first.line)
}

pub fn clumps(index: &Index) -> Vec<Row> {
    let sites: Vec<Site> = (index.callables.iter())
        .filter(|callable| callable.exported && !callable.entry && !index.is_published(callable))
        .map(|callable| Site {
            callable,
            keys: parameter_keys(callable),
        })
        .filter(|site| site.keys.len() >= SIZE)
        .collect();
    let mut reported: Vec<Clump> = Vec::new();
    for keys in candidates(&sites) {
        let has_all = |site: &&Site| keys.iter().all(|key| site.keys.iter().any(|own| own == key));
        let support: Vec<&Site> = sites.iter().filter(has_all).collect();
        let modules: FxHashSet<&str> = support.iter().map(|site| site.callable.file.as_str()).collect();
        let is_covered = (reported.iter()).any(|wider| keys.iter().all(|key| wider.keys.contains(key)));
        if support.len() >= LEAST_SITES
            && modules.len() >= LEAST_MODULES
            && !is_covered
            && !is_numeric_kernel(&keys)
            && !is_text_scan(&keys)
        {
            reported.push(Clump { keys, support });
        }
    }
    reported.into_iter().map(|clump| row(clump, index)).collect()
}
