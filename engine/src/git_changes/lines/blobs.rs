use super::super::run;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const MAX_BLOB_BYTES: u64 = 1_000_000;
const HEADER_ROOM: usize = 256;

pub fn texts<'a>(root: &Path, specs: impl Iterator<Item = &'a String>) -> HashMap<String, String> {
    let mut seen = HashSet::new();
    let unique: Vec<&String> = specs
        .filter(|spec| !spec.contains('\n') && seen.insert(spec.as_str()))
        .collect();
    if unique.is_empty() {
        return HashMap::new();
    }
    let sizes = sizes(root, &unique);
    let wanted: Vec<&String> = unique
        .iter()
        .zip(sizes)
        .filter(|(_, size)| size.is_some_and(|size| size <= MAX_BLOB_BYTES))
        .map(|(spec, _)| *spec)
        .collect();
    if wanted.is_empty() {
        return HashMap::new();
    }
    let output = run::fed(root, &["cat-file", "--batch"], &input(&wanted));
    output.map_or_else(HashMap::new, |output| parsed(&output, &wanted))
}

fn input(specs: &[&String]) -> String {
    specs.iter().map(|spec| format!("{spec}\n")).collect()
}

fn sizes(root: &Path, specs: &[&String]) -> Vec<Option<u64>> {
    let args = ["cat-file", "--batch-check=%(objecttype) %(objectsize)"];
    let output = run::fed(root, &args, &input(specs))
        .filter(|output| output.len() <= specs.len() * HEADER_ROOM)
        .unwrap_or_default();
    let text = String::from_utf8_lossy(&output);
    let mut lines = text.split('\n');
    let size = |line: Option<&str>| {
        let mut words = line?.split(' ');
        match words.next() {
            Some("blob") => words.next()?.parse().ok(),
            _ => None,
        }
    };
    specs.iter().map(|_| size(lines.next())).collect()
}

fn parsed(output: &[u8], specs: &[&String]) -> HashMap<String, String> {
    let mut texts = HashMap::new();
    let mut at = 0;
    for spec in specs {
        let Some(length) = output
            .get(at..)
            .and_then(|rest| rest.iter().position(|byte| *byte == b'\n'))
        else {
            break;
        };
        let header = String::from_utf8_lossy(&output[at..at + length]);
        let Some(size) = header
            .split(' ')
            .next_back()
            .and_then(|size| size.parse::<usize>().ok())
        else {
            break;
        };
        let start = at + length + 1;
        let end = (start + size).min(output.len());
        texts.insert(
            (*spec).clone(),
            String::from_utf8_lossy(&output[start..end]).into_owned(),
        );
        at = start + size + 1;
    }
    texts
}
