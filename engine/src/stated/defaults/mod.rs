pub mod java;
#[cfg(test)]
mod tests;

use super::facts::{Fallback, Namespace, Stated};
use super::finding;
use crate::engine::finding::Finding;
use std::collections::BTreeMap;

pub const RULE: &str = "conflicting-default";

mod values;

use values::meaning;

type Setting<'s> = (&'s str, Namespace, &'s str);

fn module<'s>(stated: &'s Stated) -> &'s str {
    let sources = stated
        .file
        .find("src/main/")
        .filter(|at| *at == 0 || stated.file[..*at].ends_with('/'));
    sources.map_or(stated.package.as_str(), |at| stated.file[..at].trim_end_matches('/'))
}

struct Read<'s> {
    file: &'s str,
    default: &'s Fallback,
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
        if seen.contains(&read.meaning.as_str()) || (read.default.conditional && usual.default.conditional) {
            continue;
        }
        seen.push(&read.meaning);
        let subject = format!("{package} {kind} {key} {}", read.meaning);
        let message = format!(
            "The {kind} `{key}` defaults to `{}` here and to `{}` at {}:{}, so what it is depends on which code reads \
             it. Give it one default, in one configuration file or constant.",
            read.default.value, usual.default.value, usual.file, usual.default.line
        );
        found.push(finding(
            read.file,
            (read.default.line, read.default.column),
            RULE,
            subject,
            message,
        ));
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
            let setting = (module(stated), default.namespace, default.key.as_str());
            settings.entry(setting).or_default().push(Read {
                file: &stated.file,
                default,
                meaning,
            });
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
