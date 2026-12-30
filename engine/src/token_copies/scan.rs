//! The detector over the tokens of a scan's files, and its report.
use super::settings::Settings;
use super::sources::Sources;
use cpd_core::detect::{PathFilters, PreparedSource, detect_prepared};
use cpd_core::models::{CpdClone, Fragment};
use serde::Serialize;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};

pub struct Copies {
    /// How many files had enough tokens to be compared.
    pub sources: usize,
    pub duplicates: Vec<Duplicate>,
}

/// One copy, with the names that jscpd's JSON report gives the fields.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Duplicate {
    lines: u32,
    fragment: String,
    tokens: u32,
    first_file: Side,
    second_file: Side,
}

#[derive(Serialize)]
struct Side {
    name: String,
    start: u32,
}

/// The files of each format, which are compared with each other alone, both in the order of their names.
fn by_format(mut sources: Vec<PreparedSource>) -> Vec<Vec<PreparedSource>> {
    sources.sort_unstable_by(|left, right| (&left.format, &left.id).cmp(&(&right.format, &right.id)));
    let mut pools: Vec<Vec<PreparedSource>> = Vec::new();
    for source in sources {
        match pools.last_mut().filter(|pool| pool[0].format == source.format) {
            Some(pool) => pool.push(source),
            None => pools.push(vec![source]),
        }
    }
    pools
}

fn side(fragment: &Fragment, roots: &[PathBuf]) -> Side {
    let path = Path::new(&fragment.source_id);
    let below = roots
        .iter()
        .find_map(|root| path.strip_prefix(root).ok())
        .unwrap_or(path);
    Side {
        name: below.to_string_lossy().into_owned(),
        start: fragment.start.line,
    }
}

fn written(text: &str, clone: &CpdClone) -> String {
    let from = clone.fragment_a.start.line.saturating_sub(1) as usize;
    let count = (clone.fragment_a.end.line as usize).saturating_sub(from);
    let lines: Vec<&str> = text.lines().skip(from).take(count).collect();
    lines.join("\n")
}

pub fn copies(settings: &Settings, sources: Sources) -> Copies {
    let Sources { read, roots, mut texts } = sources;
    let count = read.len();
    let filters = PathFilters {
        skip_local: false,
        scan_roots: &[],
        isolated_groups: &[],
    };
    let pools = by_format(read);
    let clones = detect_prepared(pools, settings.min_tokens, settings.min_lines, &filters);
    let duplicates = clones
        .iter()
        .map(|clone| Duplicate {
            lines: clone.fragment_a.end.line.saturating_sub(clone.fragment_a.start.line) + 1,
            fragment: written(text_of(&mut texts, &clone.fragment_a.source_id), clone),
            tokens: clone.token_count,
            first_file: side(&clone.fragment_a, &roots),
            second_file: side(&clone.fragment_b, &roots),
        })
        .collect();
    Copies {
        sources: count,
        duplicates,
    }
}

fn text_of<'t>(texts: &'t mut HashMap<String, String>, file: &str) -> &'t str {
    match texts.entry(file.to_string()) {
        Entry::Occupied(known) => known.into_mut(),
        Entry::Vacant(place) => place.insert(std::fs::read_to_string(file).unwrap_or_default()),
    }
}
