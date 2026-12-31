//! `report-write`: an analyzer's report, cut to the output limit and written as `compactJsonLines` of
//! `shared/values/json/pieces` writes it. Findings are copied as the text they arrive in.
mod fit;
mod pieces;

use std::collections::HashMap;
use std::io::Write;

use serde::Deserialize;
use serde_json::value::RawValue;

use crate::cli;
use pieces::{Members, Report};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan<'a> {
    analyzer: String,
    limit_bytes: Option<i64>,
    #[serde(borrow)]
    findings: Vec<Part<'a>>,
    #[serde(borrow)]
    sections: Members<'a>,
}

/// Findings of the report, in order: a file with one finding per line, or the findings themselves.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Part<'a> {
    File(String),
    #[serde(borrow)]
    Items(Vec<&'a RawValue>),
}

pub fn run(rest: &[String]) {
    let path = match rest {
        [flag, path] if flag == "--in" => path,
        _ => cli::fail("report-write takes --in <file>"),
    };
    let text = cli::args::read(path);
    let mut out = cli::args::sink(None);
    write(&text, &mut out).unwrap_or_else(|problem| cli::fail(&format!("report-write: {problem}")));
}

/// Writes the report a plan asks for. An error is returned, so that a process serving a whole run can call this.
pub fn write(plan: &str, out: &mut impl Write) -> Result<(), String> {
    let plan: Plan = serde_json::from_str(plan).map_err(|problem| problem.to_string())?;
    if plan.sections.has("findings") {
        return Err("sections must not hold findings".to_owned());
    }
    let mut files = HashMap::new();
    for part in &plan.findings {
        if let Part::File(file) = part {
            let text = std::fs::read_to_string(file).map_err(|problem| format!("{file}: {problem}"))?;
            files.insert(file.as_str(), text);
        }
    }
    let mut findings = Vec::new();
    for part in &plan.findings {
        match part {
            Part::File(file) => lines(&files[file.as_str()], &mut findings)?,
            Part::Items(items) => findings.extend_from_slice(items),
        }
    }
    let note = plan
        .limit_bytes
        .and_then(|limit| fit::within(&mut findings, &plan.sections, limit, &plan.analyzer));
    if let Some(note) = &note {
        findings.push(note);
    }
    let report = Report {
        findings: &findings,
        sections: &plan.sections,
    };
    report
        .write(out)
        .and_then(|()| out.write_all(b"\n"))
        .and_then(|()| out.flush())
        .map_err(|problem| problem.to_string())
}

fn lines<'a>(text: &'a str, findings: &mut Vec<&'a RawValue>) -> Result<(), String> {
    for line in text.lines().filter(|line| !line.is_empty()) {
        findings.push(serde_json::from_str(line).map_err(|problem| format!("{problem} in {line}"))?);
    }
    Ok(())
}
