//! A declared type on a value that was read from JSON says that a member is a `Date`, `Map` or `Set`, which JSON
//! cannot hold.
mod handled;
mod reads;
mod types;

use crate::typescript::ParsedFile;
use crate::typescript::row_fetches::find::Module;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use crate::typescript::support::nodes::Nodes;
use oxc_span::GetSpan;
use reads::Reads;
use std::collections::{BTreeMap, HashMap};
use types::{Lost, lost};

const COMMAND: &str = "lossy-json-type";
const EXTENSIONS: [&str; 4] = ["ts", "tsx", "mts", "cts"];
const SUPPORT: [&str; 6] = [".stories.", ".d.ts", "__mocks__", "__mock__", "/mocks/", ".mock."];
const NAMED: usize = 3;
/// Packages that bring dates, maps and sets back themselves.
const REVIVING: [&str; 4] = ["superjson", "devalue", "class-transformer", "serialize-javascript"];

fn considered(relative: &str) -> bool {
    has_extension(relative, &EXTENSIONS) && !SUPPORT.iter().any(|sign| relative.contains(sign))
}

fn shown(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let inner = flat
        .strip_prefix("Promise<")
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(&flat);
    if inner.chars().count() > 60 {
        "The type of this value".to_string()
    } else {
        format!("`{inner}`")
    }
}

/// Where the values that JSON cannot hold are, for each kind.
fn places(lost: &[Lost], kinds: &[&str]) -> String {
    let told = kinds.iter().map(|kind| {
        let paths: Vec<&Lost> = lost
            .iter()
            .filter(|each| each.kind == *kind && !each.path.is_empty())
            .collect();
        if paths.is_empty() {
            return format!("to hold a `{kind}`");
        }
        let named: Vec<String> = paths
            .iter()
            .take(NAMED)
            .map(|each| format!("`{}`", each.path.join(".")))
            .collect();
        let more = if paths.len() > NAMED {
            format!(" and {} more", paths.len() - NAMED)
        } else {
            String::new()
        };
        format!("with a `{kind}` in {}{more}", named.join(", "))
    });
    told.collect::<Vec<_>>().join(" and ")
}

fn message(written: &str, lost: &[Lost]) -> String {
    let mut kinds: Vec<&str> = Vec::new();
    for each in lost {
        if !kinds.contains(&each.kind) {
            kinds.push(each.kind);
        }
    }
    let real = kinds.iter().map(|kind| match *kind {
        "Date" => "a `Date` arrives as a string".to_string(),
        kind => format!("a `{kind}` arrives as a plain object"),
    });
    format!(
        "{} is declared {}, but this value comes from JSON, where {}, so its methods throw. Convert it where the value \
         is read, or declare what JSON holds.",
        shown(written),
        places(lost, &kinds),
        real.collect::<Vec<_>>().join(" and "),
    )
}

type Rows = BTreeMap<u32, String>;

fn rows(parsed: &ParsedFile) -> Rows {
    let mut rows = Rows::new();
    if REVIVING.iter().any(|name| parsed.text.contains(name)) {
        return rows;
    }
    let module = Module::of(parsed);
    let nodes = Nodes::of(module.program);
    let reads = Reads { nodes: &nodes, module };
    let mut types: HashMap<&str, Vec<Lost>> = HashMap::new();
    let mut revived: HashMap<u32, bool> = HashMap::new();
    for read in reads.all() {
        let written = nodes.text(read.written.span());
        let all = types.entry(written).or_insert_with(|| lost(module, read.written));
        let goes_on = |lost: &&Lost| match (&read.taken, lost.path.first()) {
            (Some(taken), Some(first)) => taken.contains(&first.as_str()),
            _ => true,
        };
        let left = all
            .iter()
            .filter(goes_on)
            .filter(|lost| !reads.is_converted(read.region, lost));
        let left: Vec<Lost> = left.cloned().collect();
        let mut is_revived = || {
            *revived
                .entry(read.region.start)
                .or_insert_with(|| reads.is_revived(read.region))
        };
        if !left.is_empty() && !is_revived() {
            rows.entry(read.at.start).or_insert_with(|| message(written, &left));
        }
    }
    rows
}

pub fn check() -> Check<String> {
    let concerned = |text: &str| text.contains(".json()") || text.contains("JSON.parse(");
    Check {
        command: COMMAND,
        considered,
        concerned,
        found: |file| Some(rows(file.parsed)),
    }
}

pub fn run(args: &[String]) {
    each_file(args, &check());
}
