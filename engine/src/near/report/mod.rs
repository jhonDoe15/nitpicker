//! The findings of the near-duplicate rule (`near-duplicate-report`): the pairs that are worth one shared function,
//! grouped, with the values of each message.
mod given;
mod group;
mod leave;
mod text;
mod versions;

pub(crate) use given::{Read, report_of};

use crate::near::findings::{
    Finding, Prepared, RawUnit, found_in, input_problem, parsed, prepared, unique_ids, whole_match,
};
use crate::near::judge::meaning::same_meaning;
use crate::near::text::mapped_surrogates;
use crate::near::tree::{Tree, compare_text, json_text, make, pre_order, text as text_of};
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Write;

#[derive(Deserialize)]
pub(super) struct Meaning {
    value: Option<String>,
    item: Option<String>,
}

impl Meaning {
    pub(super) fn same(&self, other: &Meaning) -> bool {
        let node = |meaning: &Meaning| {
            let mut node = make("type", Vec::new());
            node.value = text_of(meaning.value.clone());
            node.item = text_of(meaning.item.clone());
            node
        };
        same_meaning(&node(self), &node(other))
    }
}

#[derive(Deserialize)]
pub(super) struct Conversion {
    pub(super) from: Meaning,
    pub(super) to: Meaning,
    #[serde(default)]
    pub(super) foreign: bool,
}

#[derive(Deserialize)]
struct Header {
    file: String,
    name: String,
    start: i64,
    end: i64,
    #[serde(default)]
    tokens: i64,
    #[serde(rename = "final", default)]
    is_final: bool,
    #[serde(default)]
    test: bool,
    #[serde(default)]
    excepted: bool,
    converts: Option<Conversion>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    exact_copies_reported: bool,
    #[serde(default)]
    matches_only: bool,
    #[serde(default)]
    all_pairs: bool,
}

pub(super) struct Unit {
    pub(super) id: String,
    pub(super) file: String,
    pub(super) name: String,
    pub(super) start: i64,
    pub(super) end: i64,
    pub(super) tokens: i64,
    pub(super) test: bool,
    pub(super) excepted: bool,
    pub(super) converts: Option<Conversion>,
    pub(super) tree: Tree,
}

/// One function of a pair, and which side of its finding it is.
#[derive(Clone, Copy)]
pub(super) struct Side<'u> {
    pub(super) unit: &'u Unit,
    pub(super) side: usize,
}

pub(super) struct Match<'u> {
    pub(super) finding: Finding,
    pub(super) pair: [Side<'u>; 2],
}

pub(super) struct Report {
    pub(super) path: String,
    pub(super) identity: String,
    pub(super) symbol: String,
    pub(super) line: i64,
    pub(super) name: String,
    pub(super) other: String,
    pub(super) difference: String,
    pub(super) fix: String,
}

pub(super) fn nodes(tree: &Tree) -> Vec<&Tree> {
    let mut found = Vec::new();
    pre_order(tree, &mut found);
    found
}

pub(super) fn list_names(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

fn matched<'u>(finding: Finding, units: &HashMap<&str, &'u Unit>) -> Match<'u> {
    let located = [0, 1].map(|side| Side {
        unit: units[finding.units[side].as_str()],
        side,
    });
    let [first, second] = located;
    let pair = if compare_text(&second.unit.id, &first.unit.id).is_gt() {
        [second, first]
    } else {
        [first, second]
    };
    Match { finding, pair }
}

/// The alignment of any two functions, each canonicalized once.
struct Wholes<'u> {
    units: HashMap<&'u str, &'u Unit>,
    ready: HashMap<String, Prepared>,
}

impl<'u> Wholes<'u> {
    fn matched(&mut self, first: &str, other: &str) -> Option<Match<'u>> {
        for id in [first, other] {
            if !self.ready.contains_key(id) {
                let unit = self.units[id];
                let raw = RawUnit {
                    id: unit.id.clone(),
                    file: unit.file.clone(),
                    name: unit.name.clone(),
                    is_final: false,
                };
                self.ready.insert(id.to_owned(), prepared(&raw, unit.tree.clone()));
            }
        }
        let finding = whole_match(&self.ready[first], &self.ready[other])?;
        Some(matched(finding, &self.units))
    }
}

/// The findings of the pairs that are worth one shared function, ungrouped, as the extraction fixes read them.
fn matching(units: &[Unit], findings: Vec<Finding>, exact_reported: bool) -> Vec<String> {
    let by_id: HashMap<&str, &Unit> = units.iter().map(|unit| (unit.id.as_str(), unit)).collect();
    findings
        .into_iter()
        .map(|finding| matched(finding, &by_id))
        .filter(|found| leave::is_copy(found, exact_reported) && !versions::is_other_version(found.pair))
        .map(|found| found.finding.line())
        .collect()
}

fn reported(units: &[Unit], findings: Vec<Finding>, exact_reported: bool) -> Vec<Report> {
    let by_id: HashMap<&str, &Unit> = units.iter().map(|unit| (unit.id.as_str(), unit)).collect();
    let matches: Vec<Match> = findings.into_iter().map(|finding| matched(finding, &by_id)).collect();
    let copies: Vec<bool> = matches
        .par_iter()
        .map(|found| leave::is_copy(found, exact_reported))
        .collect();
    let versioned = matches.iter().filter(|found| {
        found.finding.run.is_none() && versions::is_other_version(found.pair) && leave::is_copy(found, true)
    });
    let mut reports = versions::module_reports(&versioned.collect::<Vec<_>>());
    let kept: Vec<Match> = matches
        .into_iter()
        .zip(copies)
        .filter_map(|(found, is_copy)| (is_copy && !versions::is_other_version(found.pair)).then_some(found))
        .collect();
    let mut wholes = Wholes {
        units: by_id,
        ready: HashMap::new(),
    };
    let kept = versions::without_older(kept, |first, other| wholes.matched(first, other).is_some());
    let groups = group::copy_groups(kept, |first, other| {
        let found = wholes.matched(first, other)?;
        (!versions::is_other_version(found.pair) && leave::is_copy(&found, true)).then_some(found)
    });
    reports.extend(groups.iter().map(text::group_report));
    reports
}

fn line(report: &Report) -> String {
    let mut line = String::from("{\"path\":");
    json_text(&mut line, Some(&report.path));
    line.push_str(",\"identity\":");
    json_text(&mut line, Some(&report.identity));
    line.push_str(",\"symbol\":");
    json_text(&mut line, Some(&report.symbol));
    line.push_str(&format!(",\"line\":{},\"values\":{{\"name\":", report.line));
    json_text(&mut line, Some(&report.name));
    line.push_str(",\"other\":");
    json_text(&mut line, Some(&report.other));
    line.push_str(",\"difference\":");
    json_text(&mut line, Some(&report.difference));
    line.push_str(",\"fix\":");
    json_text(&mut line, Some(&report.fix));
    line.push_str("}}");
    line
}

/// The input is a line of options, then each unit's line with its tree on the next one. Each output line is a
/// finding's place and message values, with `matchesOnly` one kept pair, or with `allPairs` every pair judged a copy.
pub fn near_duplicate_report(args: &[String]) {
    let (input, out) = crate::cli::in_and_out("near-duplicate-report", args);
    let text = crate::cli::args::read(&input);
    let mut lines = text.lines();
    let first = lines.next().unwrap_or_else(|| input_problem("no options"));
    let options: Options = serde_json::from_str(first).unwrap_or_else(|problem| input_problem(problem));
    let mut headers = Vec::new();
    let mut trees = Vec::new();
    while let Some(header) = lines.next() {
        let header = mapped_surrogates(header);
        headers.push(serde_json::from_str::<Header>(&header).unwrap_or_else(|problem| input_problem(problem)));
        trees.push(lines.next().unwrap_or_else(|| input_problem("a unit without a tree")));
    }
    let trees = parsed(&trees);
    let mut raw: Vec<RawUnit> = headers
        .iter()
        .map(|header| RawUnit {
            id: format!("{}#{}", header.file, header.name),
            file: header.file.clone(),
            name: header.name.clone(),
            is_final: header.is_final,
        })
        .collect();
    unique_ids(&mut raw);
    let findings = found_in(&raw, &trees);
    let units: Vec<Unit> = headers
        .into_iter()
        .zip(&raw)
        .zip(trees)
        .map(|((header, raw), tree)| Unit {
            id: raw.id.clone(),
            file: header.file,
            name: header.name,
            start: header.start,
            end: header.end,
            tokens: header.tokens,
            test: header.test,
            excepted: header.excepted,
            converts: header.converts,
            tree,
        })
        .collect();
    let written: Vec<String> = if options.all_pairs {
        findings.iter().map(crate::near::findings::Finding::line).collect()
    } else if options.matches_only {
        matching(&units, findings, options.exact_copies_reported)
    } else {
        reported(&units, findings, options.exact_copies_reported)
            .iter()
            .map(line)
            .collect()
    };
    let mut sink = crate::cli::args::sink(Some(&out));
    for written in written {
        writeln!(sink, "{written}").expect("write");
    }
    sink.flush().expect("write");
}
