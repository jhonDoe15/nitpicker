//! `duplicate-definition`: a small definition that another module of the package has too.
use super::{Context, Definition, Said, Source, finding, listed};
use crate::project::by_code_units;
use crate::project::rows::Row;
use crate::typescript::rules::support::static_value::coerce::string_number;
use std::collections::HashMap;
use std::hash::Hash;

const RULE: &str = "duplicate-definition";
const CONSTANT: &str = "const";
const LARGEST_SMALL_NUMBER: f64 = 10_000.0;
/// From this size on `duplicate-clone` finds a copy.
const CLONE_LINES: usize = 5;
const CLONE_TOKENS: usize = 50;

#[derive(Clone, Copy)]
pub struct Copy<'s> {
    pub path: &'s str,
    pub definition: &'s Definition,
}

/// How a rule puts definitions together.
pub struct Grouping<Comparable, Key> {
    pub rule: &'static str,
    pub across_packages: bool,
    pub is_comparable: Comparable,
    pub key: Key,
}

/// The definitions with one key that are in more than one file, in the order the first of each comes up.
pub fn groups<'s, K: Eq + Hash>(
    sources: &'s [Source],
    context: &Context,
    grouping: &Grouping<impl Fn(&Definition) -> bool, impl Fn(&'s Definition) -> K>,
) -> Vec<Vec<Copy<'s>>> {
    let mut places: HashMap<(&str, K), usize> = HashMap::new();
    let mut found: Vec<Vec<Copy>> = Vec::new();
    for source in sources {
        if context.exceptions.excepts(grouping.rule, &[&source.path]) {
            continue;
        }
        let package = if grouping.across_packages { "" } else { &*source.package };
        for definition in source
            .definitions
            .iter()
            .filter(|definition| (grouping.is_comparable)(definition))
        {
            let place = *places.entry((package, (grouping.key)(definition))).or_insert_with(|| {
                found.push(Vec::new());
                found.len() - 1
            });
            found[place].push(Copy {
                path: &source.path,
                definition,
            });
        }
    }
    found.retain(|copies| copies.iter().any(|copy| copy.path != copies[0].path));
    found
}

/// Whether a definition of so many lines and tokens is left to `duplicate-clone`.
pub fn is_large_enough_for_clones(lines: usize, tokens: usize) -> bool {
    lines >= CLONE_LINES && tokens >= CLONE_TOKENS
}

/// A number without the letter that says its type.
fn without_type(value: &str) -> &str {
    let Some((at, last)) = value.char_indices().next_back() else {
        return value;
    };
    let number = &value[..at];
    let unsigned = number.strip_prefix('-').unwrap_or(number);
    let hexadecimal = unsigned.strip_prefix("0x").or_else(|| unsigned.strip_prefix("0X"));
    let is_number = hexadecimal
        .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_hexdigit()))
        || !unsigned.is_empty()
            && unsigned
                .chars()
                .all(|digit| digit.is_ascii_digit() || matches!(digit, '.' | 'e' | 'E' | '+' | '-'))
        || number == "-";
    if is_number && matches!(last.to_ascii_lowercase(), 'l' | 'f' | 'd') {
        number
    } else {
        value
    }
}

/// A small number that only its package or module reads: two that are equal may still change apart.
fn is_tuning_knob(definition: &Definition) -> bool {
    let tokens = &definition.tokens;
    let Some(assigned) = tokens.iter().position(|token| token == "=") else {
        return false;
    };
    let has = |modifier: &str| tokens[..assigned].iter().any(|token| token == modifier);
    let is_package_static = has("static") && !has("public") && !has("protected");
    if definition.kind != CONSTANT || !(is_package_static || has("internal") && has(CONSTANT)) {
        return false;
    }
    let value = tokens[assigned + 1..].concat();
    let value = value.strip_suffix(';').unwrap_or(&value).replace('_', "");
    let value = without_type(&value);
    string_number(value.strip_prefix('-').unwrap_or(value)).abs() <= LARGEST_SMALL_NUMBER
}

fn is_comparable(definition: &Definition) -> bool {
    let is_shared = definition.is_exported()
        && match &*definition.kind {
            "type" | "interface" => true,
            CONSTANT => definition.literal,
            _ => false,
        };
    definition.is_used
        && !definition.tokens.is_empty()
        && (definition.kind == "function" || is_shared)
        && !is_tuning_knob(definition)
        && !is_large_enough_for_clones(definition.lines.unwrap_or(1), definition.size())
}

fn same(kind: &str) -> &'static str {
    match kind {
        CONSTANT => "the same value",
        "function" => "the same code",
        "type" | "interface" => "the same shape",
        _ => "",
    }
}

fn fix(is_exported: bool, others: &[Copy], private: &str) -> String {
    if is_exported {
        return "Keep one definition and import it.".to_string();
    }
    let exported = others
        .iter()
        .filter(|other| other.definition.is_exported())
        .map(|other| other.path);
    match exported.min_by(|left, right| by_code_units(left, right)) {
        Some(other) => format!("Import it from {other} instead."),
        None => private.to_string(),
    }
}

/// `private_fix` is what to do about copies that no module exports.
pub fn duplicate_definitions<'s>(sources: &'s [Source], context: &Context, private_fix: Option<&str>) -> Vec<Row> {
    let grouping = Grouping {
        rule: RULE,
        across_packages: context.duplicates_across_packages,
        is_comparable,
        key: |definition: &'s Definition| (&*definition.kind, &*definition.name, definition.key()),
    };
    let private_fix = private_fix.unwrap_or("Move it to one module and import it.");
    let row = |copy: &Copy, copies: &[Copy]| {
        let Copy { path, definition } = *copy;
        let others: Vec<Copy> = copies.iter().filter(|other| other.path != path).copied().collect();
        let mut paths: Vec<&str> = others.iter().map(|other| other.path).collect();
        paths.sort_by(|left, right| by_code_units(left, right));
        let label = definition.label();
        let said = Said {
            rule: RULE,
            identity: format!("duplicate:{label}"),
            text: format!(
                "{label} is also defined with {} in {}.",
                same(&definition.kind),
                listed(&paths)
            ),
            form: &fix(definition.is_exported(), &others, private_fix),
        };
        finding(path, said).symbol(&definition.name).line(definition.line)
    };
    let groups = groups(sources, context, &grouping);
    groups
        .iter()
        .flat_map(|copies| copies.iter().map(|copy| row(copy, copies)))
        .collect()
}
