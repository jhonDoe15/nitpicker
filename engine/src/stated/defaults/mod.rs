pub mod java;
#[cfg(test)]
mod tests;

use super::facts::{Default, Namespace, Stated};
use super::finding;
use crate::engine::finding::Finding;
use std::collections::BTreeMap;

pub const RULE: &str = "conflicting-default";

const UNITS: [(&str, f64); 5] = [("ms", 1.0), ("s", 1e3), ("m", 6e4), ("h", 3.6e6), ("d", 8.64e7)];

fn number(written: &str) -> Option<f64> {
    let digits = written.replace('_', "");
    let digits = digits.strip_suffix(['l', 'L']).unwrap_or(&digits);
    digits.parse().ok()
}

fn duration(written: &str) -> Option<f64> {
    UNITS.iter().find_map(|(unit, scale)| {
        let amount = written.strip_suffix(unit)?;
        amount.parse::<u64>().ok().map(|amount| amount as f64 * scale)
    })
}

fn meaning(written: &str) -> String {
    let trimmed = written.trim();
    if trimmed.eq_ignore_ascii_case("true") || trimmed.eq_ignore_ascii_case("false") {
        return trimmed.to_ascii_lowercase();
    }
    match number(trimmed).or_else(|| duration(trimmed)) {
        Some(value) => value.to_string(),
        None => trimmed.split(',').map(str::trim).collect::<Vec<_>>().join(","),
    }
}

type Setting<'s> = (&'s str, Namespace, &'s str);

struct Read<'s> {
    file: &'s str,
    default: &'s Default,
    meaning: String,
}

fn usual<'r>(reads: &'r [Read<'r>]) -> &'r Read<'r> {
    let count = |read: &Read| reads.iter().filter(|other| other.meaning == read.meaning).count();
    let mut usual = &reads[0];
    for read in reads {
        if count(read) > count(usual) {
            usual = read;
        }
    }
    usual
}

fn report(package: &str, namespace: Namespace, key: &str, reads: &[Read]) -> Vec<Finding> {
    let usual = usual(reads);
    let mut seen = vec![usual.meaning.as_str()];
    let kind = match namespace {
        Namespace::Property => "property",
        Namespace::Environment => "environment variable",
    };
    let mut found = Vec::new();
    for read in reads {
        if seen.contains(&read.meaning.as_str()) {
            continue;
        }
        seen.push(&read.meaning);
        let subject = format!("{package} {kind} {key} {}", read.meaning);
        let message = format!(
            "The {kind} `{key}` defaults to `{}` here and to `{}` at {}:{}, so what it is depends on which code reads \
             it. Give it one default, in one configuration file or constant.",
            read.default.value, usual.default.value, usual.file, usual.default.line
        );
        found.push(finding(read.file, (read.default.line, read.default.column), RULE, subject, message));
    }
    found
}

pub fn findings(files: &[Stated]) -> Vec<Finding> {
    let mut settings: BTreeMap<Setting, Vec<Read>> = BTreeMap::new();
    for stated in files {
        for default in &stated.defaults {
            let meaning = meaning(&default.value);
            if meaning.is_empty() {
                continue;
            }
            let setting = (stated.package.as_str(), default.namespace, default.key.as_str());
            settings.entry(setting).or_default().push(Read { file: &stated.file, default, meaning });
        }
    }
    settings
        .into_iter()
        .flat_map(|((package, namespace, key), mut reads)| {
            reads.sort_by_key(|read| (read.file, read.default.line, read.default.column));
            report(package, namespace, key, &reads)
        })
        .collect()
}
