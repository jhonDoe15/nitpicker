//! The key of a definition: a digest of its code with what the names in it stand for, so that two definitions with one
//! key are the same code that reads the same things.
use super::{Bindings, is_accessed};
use crate::java::reuse::definitions::lookups::names_of;
use crate::project::{by_code_units, identity::hash};
use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

const CONSTANT: &str = "const";

fn patterns() -> &'static [Regex; 2] {
    static PATTERNS: OnceLock<[Regex; 2]> = OnceLock::new();
    PATTERNS
        .get_or_init(|| [r"^\p{Lu}", r"^\p{Lu}[\p{Lu}\p{N}_]+$"].map(|pattern| Regex::new(pattern).expect("pattern")))
}

fn starts_uppercase(name: &str) -> bool {
    match name.as_bytes().first() {
        Some(first) if first.is_ascii() => first.is_ascii_uppercase(),
        _ => patterns()[0].is_match(name),
    }
}

fn is_constant_name(name: &str) -> bool {
    starts_uppercase(name) && patterns()[1].is_match(name)
}

/// What a name that the file does not import from the project stands for, where that is known.
fn local_reference(bindings: &Bindings, local: &str, own: usize) -> Option<String> {
    let parsed = &bindings.entry.parsed;
    let same_name = bindings.by_name.get(local).map_or(&[][..], Vec::as_slice);
    let other = same_name
        .iter()
        .find(|at| **at != own)
        .map(|at| &parsed.definitions[*at]);
    if let Some(constant) = other.filter(|other| other.kind == CONSTANT && other.literal == Some(true)) {
        return Some(format!("{local}=literal:{}", parsed.text(constant)));
    }
    if other.is_some() || bindings.declared_types.contains(local) || bindings.member_names.contains(local) {
        return Some(format!("{local}={}", bindings.entry.file));
    }
    if let Some(path) = bindings.external.get(local) {
        return Some(format!("{local}=ext:{path}"));
    }
    let stars = bindings.stars.as_ref().filter(|_| starts_uppercase(local))?;
    Some(format!("{local}=stars:{stars}"))
}

/// The key of the definition at `own` in the file.
pub fn definition_key<'e>(bindings: &Bindings<'e>, own: usize) -> String {
    let parsed = &bindings.entry.parsed;
    let definition = &parsed.definitions[own];
    let mut seen: HashSet<&'e str> = HashSet::new();
    let mut references: Vec<String> = Vec::new();
    let mut is_inherited = false;
    for index in definition.start..definition.end {
        if is_accessed(&parsed.tokens, index) {
            continue;
        }
        for local in names_of(&parsed.tokens[index], parsed.kotlin) {
            if !seen.insert(local) {
                continue;
            }
            let targets = bindings.targets(local);
            let reference = if !targets.is_empty() {
                let places = targets.iter().map(|target| format!("{}#{}", target.file, target.name));
                Some(format!("{local}={}", places.collect::<Vec<_>>().join("|")))
            } else if local == definition.name {
                None
            } else {
                local_reference(bindings, local, own)
            };
            is_inherited |= reference.is_none() && is_constant_name(local);
            references.extend(reference);
        }
    }
    let supertypes = definition.supertypes.as_deref().filter(|_| is_inherited);
    references.sort_by(|left, right| by_code_units(left, right));
    references.dedup();
    hash(&format!(
        "{}|{}|{}",
        parsed.text(definition),
        supertypes.unwrap_or_default(),
        references.join(",")
    ))
}
