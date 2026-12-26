//! The findings report of `java` and `typescript-lint` (`spec/engine-report.schema.json`): `schemaVersion`, the
//! engine, the command, the findings as objects with the same keys in every language and one list of the files and
//! rules handed back to the caller. `--format sarif` writes the same findings as SARIF 2.1.0. The commands that
//! write facts rather than findings start their output with the same `header` and hand files back in one form,
//! `fact_hand_back` (`spec/engine-facts/`).
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::fmt::Write as _;

pub const SCHEMA_VERSION: u64 = 1;

/// The rules of a hand-back when the whole file is handed back.
pub const EVERY_RULE: &str = "*";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Report,
    Sarif,
}

impl Format {
    /// The format `--format` names, the report by default; an unknown name stops the run.
    pub fn given() -> Format {
        crate::engine::settings::text("--format").map_or(Format::Report, |name| {
            Format::named(name).unwrap_or_else(|problem| crate::cli::fail(&problem))
        })
    }

    pub fn named(name: &str) -> Result<Format, String> {
        match name {
            "json" => Ok(Format::Report),
            "sarif" => Ok(Format::Sarif),
            other => Err(format!("--format is json or sarif, not {other:?}")),
        }
    }
}

/// Why the engine hands a file, or some rules on it, back to the caller.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Reason {
    /// The engine cannot read or parse the file, or a rule failed on it.
    Unparsed,
    /// The rules need the compiler's types, which are not available for the file.
    NoTypes,
    /// The rules are not answered on this file: the tool the engine replaces runs them.
    NotAnswered,
}

impl Reason {
    pub fn code(self) -> &'static str {
        match self {
            Reason::Unparsed => "unparsed",
            Reason::NoTypes => "no-types",
            Reason::NotAnswered => "not-answered",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HandBack {
    pub file: String,
    pub rules: Vec<String>,
    pub reason: Reason,
    pub detail: Option<String>,
}

/// One finding: `end` when the engine knows where it ends, `data` for what one language or rule adds.
pub fn finding(
    file: &str,
    rule: &str,
    (line, column): (usize, usize),
    end: Option<(usize, usize)>,
    message: &str,
    data: Map<String, Value>,
) -> Value {
    let mut value = json!({ "file": file, "rule": rule, "line": line, "column": column });
    if let Some((end_line, end_column)) = end {
        value["endLine"] = json!(end_line);
        value["endColumn"] = json!(end_column);
    }
    value["message"] = json!(message);
    if !data.is_empty() {
        value["data"] = Value::Object(data);
    }
    value
}

/// The hand-backs of a run, one per file, reason and detail, in the order they were first given.
#[derive(Default)]
pub struct HandBacks {
    list: Vec<HandBack>,
    index: HashMap<(String, Reason, Option<String>), usize>,
}

impl HandBacks {
    pub fn add(&mut self, file: &str, rules: impl IntoIterator<Item = String>, reason: Reason, detail: Option<String>) {
        let key = (file.to_string(), reason, detail.clone());
        let at = *self.index.entry(key).or_insert_with(|| {
            self.list.push(HandBack {
                file: file.to_string(),
                rules: Vec::new(),
                reason,
                detail,
            });
            self.list.len() - 1
        });
        let known = &mut self.list[at].rules;
        for rule in rules {
            if !known.contains(&rule) {
                known.push(rule);
            }
        }
    }

    pub fn list(&self) -> &[HandBack] {
        &self.list
    }
}

fn hand_back_value(hand_back: &HandBack) -> Value {
    let mut value = json!({ "file": hand_back.file, "rules": hand_back.rules, "reason": hand_back.reason.code() });
    if let Some(detail) = &hand_back.detail {
        value["detail"] = json!(detail);
    }
    value
}

/// The fields every JSON output of the engine starts with: the schema version, the engine and the command. A command
/// that writes JSON lines writes them as its first line.
pub fn header(command: &str) -> Value {
    json!({
        "schemaVersion": SCHEMA_VERSION,
        "engine": { "name": "nitpicker-engine", "version": env!("CARGO_PKG_VERSION") },
        "command": command,
    })
}

/// A file a fact command could not read, in the form every fact command writes.
pub fn fact_hand_back(file: &str, reason: Reason, detail: Option<&str>) -> Value {
    let mut value = json!({ "file": file, "reason": reason.code() });
    if let Some(detail) = detail {
        value["detail"] = json!(detail);
    }
    value
}

/// The JSON line of a fact command for a file it hands back.
pub fn fact_hand_back_line(file: &str, reason: Reason, detail: Option<&str>) -> Value {
    json!({ "handBack": fact_hand_back(file, reason, detail) })
}

/// The output of a fact command that writes one JSON document: the header, the files it hands back, then the
/// command's own fields (`body`, an object).
pub fn facts(command: &str, hand_backs: Vec<Value>, body: Value) -> Value {
    let mut value = header(command);
    value["handBacks"] = Value::Array(hand_backs);
    if let Value::Object(fields) = body {
        for (key, field) in fields {
            value[key] = field;
        }
    }
    value
}

/// The report: the fields every command writes, then the command's own (`extra`).
pub fn report(command: &str, findings: Vec<Value>, hand_backs: &[HandBack], extra: Map<String, Value>) -> Value {
    let mut value = header(command);
    value["findings"] = Value::Array(findings);
    value["handBacks"] = Value::Array(hand_backs.iter().map(hand_back_value).collect());
    for (key, field) in extra {
        value[key] = field;
    }
    value
}

/// A rule whose name starts with `_` is a note for the caller (what a check may report, what Lombok rewrote), not a
/// finding: SARIF leaves it out.
fn is_note(rule: &str) -> bool {
    rule.starts_with('_')
}

fn uri(path: &str) -> String {
    let unix = path.replace('\\', "/");
    let absolute = unix.starts_with('/') || unix.as_bytes().get(1) == Some(&b':');
    let mut encoded = String::new();
    for byte in unix.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'/'
            | b':'
            | b'@'
            | b'+'
            | b'='
            | b',' => encoded.push(byte as char),
            other => {
                let _ = write!(encoded, "%{other:02X}");
            }
        }
    }
    match absolute {
        true if encoded.starts_with('/') => format!("file://{encoded}"),
        true => format!("file:///{encoded}"),
        false => encoded,
    }
}

fn number(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(Value::as_u64)
}

fn location(file: &str, region: Option<Value>) -> Value {
    let mut physical = json!({ "artifactLocation": { "uri": uri(file) } });
    if let Some(region) = region {
        physical["region"] = region;
    }
    json!({ "physicalLocation": physical })
}

fn region(finding: &Value) -> Value {
    let line = number(finding, "line").unwrap_or(1).max(1);
    let mut region = json!({ "startLine": line, "startColumn": number(finding, "column").unwrap_or(1).max(1) });
    if let (Some(end_line), Some(end_column)) = (number(finding, "endLine"), number(finding, "endColumn")) {
        region["endLine"] = json!(end_line.max(line));
        region["endColumn"] = json!(end_column.max(1));
    }
    region
}

/// The findings and hand-backs of a report as one SARIF 2.1.0 run.
pub fn sarif(findings: &[Value], hand_backs: &[HandBack]) -> Value {
    let text = |finding: &Value, key: &str| finding.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut rules: Vec<String> = Vec::new();
    let mut results = Vec::new();
    for finding in findings {
        let rule = text(finding, "rule");
        if is_note(&rule) {
            continue;
        }
        let index = rules.iter().position(|known| *known == rule).unwrap_or_else(|| {
            rules.push(rule.clone());
            rules.len() - 1
        });
        let mut result = json!({
            "ruleId": rule,
            "ruleIndex": index,
            "level": "warning",
            "message": { "text": text(finding, "message") },
            "locations": [location(&text(finding, "file"), Some(region(finding)))],
        });
        if let Some(data) = finding.get("data") {
            result["properties"] = data.clone();
        }
        results.push(result);
    }
    let notifications: Vec<Value> = hand_backs
        .iter()
        .map(|hand_back| {
            let rules = hand_back.rules.join(", ");
            let detail = hand_back
                .detail
                .as_deref()
                .map_or_default(|detail| format!(": {detail}"));
            json!({
                "level": "note",
                "descriptor": { "id": hand_back.reason.code() },
                "message": { "text": format!("{} ({rules}){detail}", hand_back.reason.code()) },
                "locations": [location(&hand_back.file, None)],
                "properties": { "rules": hand_back.rules },
            })
        })
        .collect();
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": { "driver": {
                "name": "nitpicker-engine",
                "version": env!("CARGO_PKG_VERSION"),
                "rules": rules.iter().map(|rule| json!({ "id": rule })).collect::<Vec<_>>(),
            } },
            "invocations": [{ "executionSuccessful": true, "toolExecutionNotifications": notifications }],
            "results": results,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_become_file_uris_and_relative_paths_stay_relative() {
        assert_eq!(uri("/a b/C#.java"), "file:///a%20b/C%23.java");
        assert_eq!(uri("C:\\src\\A.java"), "file:///C:/src/A.java");
        assert_eq!(uri("src/a.ts"), "src/a.ts");
    }

    #[test]
    fn hand_backs_of_one_file_and_reason_merge() {
        let mut hand_backs = HandBacks::default();
        hand_backs.add("A.java", ["X".to_string()], Reason::NotAnswered, None);
        hand_backs.add("A.java", [EVERY_RULE.to_string()], Reason::Unparsed, None);
        hand_backs.add("A.java", ["Y".to_string(), "X".to_string()], Reason::NotAnswered, None);
        assert_eq!(hand_backs.list().len(), 2);
        assert_eq!(hand_backs.list()[0].rules, ["X", "Y"]);
    }

    #[test]
    fn sarif_leaves_out_notes_and_lines_before_the_first() {
        let findings = vec![
            finding("A.java", "_MayReport", (1, 1), None, "", Map::new()),
            finding("A.java", "SystemOut", (0, 0), Some((0, 4)), "found", Map::new()),
        ];
        let run = &sarif(&findings, &[])["runs"][0];
        assert_eq!(run["results"].as_array().map(Vec::len), Some(1));
        assert_eq!(
            run["results"][0]["locations"][0]["physicalLocation"]["region"],
            json!({ "startLine": 1, "startColumn": 1, "endLine": 1, "endColumn": 4 })
        );
        assert_eq!(run["tool"]["driver"]["rules"], json!([{ "id": "SystemOut" }]));
    }
}
