//! `fitFindings` of `shared/report-output`: the rules with the most bytes of findings are left out until the report
//! fits, and a tool error says which.
use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::value::{RawValue, to_raw_value};

use super::pieces::Members;
use crate::engine::collation::locale_compare;

const NOTE_RESERVE_BYTES: i64 = 64 * 1024;
const BYTES_PER_MEGABYTE: i64 = 1024 * 1024;
const MAX_NAMED_RULES: usize = 20;
const RULE: &str = "output-limit";

#[derive(Deserialize, Default)]
struct Named<'a> {
    #[serde(borrow)]
    tool: Option<&'a RawValue>,
    #[serde(borrow)]
    rule: Option<&'a RawValue>,
    #[serde(borrow)]
    classification: Option<&'a RawValue>,
}

struct Group {
    rule: String,
    bytes: i64,
    findings: usize,
}

/// The rule a finding counts for, unless it is one that is never left out.
fn cuttable(finding: &RawValue) -> Option<String> {
    let object = Some(finding.get()).filter(|text| text.starts_with('{'));
    let named: Named = object
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    (text_of(named.classification) != "tool-error").then(|| format!("{}/{}", text_of(named.tool), text_of(named.rule)))
}

/// The text of a string value. One with a lone surrogate, which has no text in Rust, keeps its escapes.
fn text_of(value: Option<&RawValue>) -> String {
    let Some(raw) = value.map(RawValue::get).filter(|raw| raw.starts_with('"')) else {
        return String::new();
    };
    serde_json::from_str(raw).unwrap_or_else(|_| raw.trim_matches('"').to_owned())
}

fn size(finding: &RawValue) -> i64 {
    finding.get().len() as i64 + 1
}

/// Cuts the findings to what fits and returns the tool error that says so, if anything was left out.
pub(super) fn within(
    findings: &mut Vec<&RawValue>,
    sections: &Members,
    limit: i64,
    analyzer: &str,
) -> Option<Box<RawValue>> {
    let available = limit - sections.empty_report_bytes() - NOTE_RESERVE_BYTES;
    let rules: Vec<Option<String>> = findings.iter().map(|finding| cuttable(finding)).collect();
    let mut at_rule: HashMap<&str, usize> = HashMap::new();
    let mut largest: Vec<Group> = Vec::new();
    let mut left = 0;
    for (finding, rule) in findings.iter().zip(&rules) {
        left += size(finding);
        if let Some(rule) = rule {
            let at = *at_rule.entry(rule).or_insert_with(|| {
                largest.push(Group {
                    rule: rule.clone(),
                    bytes: 0,
                    findings: 0,
                });
                largest.len() - 1
            });
            let group = &mut largest[at];
            group.bytes += size(finding);
            group.findings += 1;
        }
    }
    largest.sort_by(|one, other| {
        other
            .bytes
            .cmp(&one.bytes)
            .then_with(|| locale_compare(&one.rule, &other.rule))
    });
    let cut: Vec<Group> = largest
        .into_iter()
        .take_while(|group| {
            let over = left > available;
            left -= group.bytes;
            over
        })
        .collect();
    if cut.is_empty() {
        return None;
    }
    let dropped: HashSet<&str> = cut.iter().map(|group| group.rule.as_str()).collect();
    let mut at = rules.iter();
    findings.retain(|_| {
        !at.next()
            .expect("a rule per finding")
            .as_deref()
            .is_some_and(|rule| dropped.contains(rule))
    });
    Some(note(analyzer, &cut, limit))
}

fn note(analyzer: &str, cut: &[Group], limit: i64) -> Box<RawValue> {
    let total: usize = cut.iter().map(|group| group.findings).sum();
    let named: Vec<String> = cut
        .iter()
        .take(MAX_NAMED_RULES)
        .map(|group| format!("{} ({})", group.rule, group.findings))
        .collect();
    let more = match cut.len() - named.len() {
        0 => String::new(),
        more => format!(" and {more} more rules"),
    };
    let message = format!(
        "The {analyzer} analyzer found more than the {} MB its output holds, so the {total} findings of its largest \
         rules were left out and the rest is reported: {}{more}. Exclude generated or vendored code, or gate the \
         project in smaller parts, to see them",
        limit.div_euclid(BYTES_PER_MEGABYTE),
        named.join(", "),
    );
    #[derive(serde::Serialize)]
    struct Note<'a> {
        tool: &'a str,
        rule: &'a str,
        path: &'a str,
        identity: &'a str,
        message: String,
        classification: &'a str,
    }
    to_raw_value(&Note {
        tool: analyzer,
        rule: RULE,
        path: ".",
        identity: RULE,
        message,
        classification: "tool-error",
    })
    .expect("strings serialize")
}
