//! `Report.java`: the rows of one module's `effects.json`, with the same members in the same order, after the header
//! every engine output starts with and the class files handed back.
use super::flow::method::MethodFlow;
use super::flow::origins::{self, Origins};
use crate::engine::report;
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::fmt::Write;

pub(super) type Row = Vec<(&'static str, Value)>;

/// The detail of the hand-back of a project class file the engine cannot read.
const UNREAD: &str = "unreadable class file";

#[derive(Default)]
pub struct Report {
    violations: Vec<Row>,
    covered: Vec<Row>,
    seen: HashSet<String>,
    pub classes: u32,
    pub skipped: u32,
    /// The project class files that could not be read, which `skipped` counts.
    pub unread: Vec<String>,
    pub unreadable_libraries: u32,
    notes: Vec<(&'static str, Row)>,
}

/// The outermost class of a class name.
fn top_level(internal_name: &str) -> &str {
    let from = internal_name.rfind('/').map_or(0, |slash| slash + 1);
    internal_name[from..]
        .find('$')
        .map_or(internal_name, |dollar| &internal_name[..from + dollar])
}

/// The first line of the statement around a node: the smallest line among the values the node takes, when it is
/// less than 20 lines above the node's own.
fn first_line(flow: &MethodFlow, index: usize, line: i32) -> i32 {
    let mut first = line;
    let mut queue = VecDeque::from([index as u32]);
    let mut visited = HashSet::new();
    let origins = Origins::new(flow);
    while visited.len() < 200 {
        let Some(next) = queue.pop_front() else { break };
        if !visited.insert(next) {
            continue;
        }
        let at = next as usize;
        let own = flow.line(at);
        if own > 0 && own < first && line.wrapping_sub(own) < 20 {
            first = own;
        }
        if at == index || !origins::is_load(flow, at) {
            flow.operands(at)
                .iter()
                .for_each(|operand| queue.extend(origins.sources(Some(operand))));
        }
    }
    first
}

/// Java's `Report.quote`.
fn quote(out: &mut String, text: &str) {
    out.push('"');
    for unit in text.chars() {
        match unit {
            '"' | '\\' => out.extend(['\\', unit]),
            control if (control as u32) < 0x20 => {
                write!(out, "\\u{:04x}", control as u32).expect("writing to a string");
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

fn value(out: &mut String, value: &Value) {
    match value {
        Value::String(text) => quote(out, text),
        Value::Array(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                out.push_str(if at == 0 { "" } else { "," });
                self::value(out, item);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

fn row(out: &mut String, row: &Row) {
    out.push('{');
    for (at, (key, member)) in row.iter().enumerate() {
        out.push_str(if at == 0 { "" } else { "," });
        quote(out, key);
        out.push(':');
        value(out, member);
    }
    out.push('}');
}

impl Report {
    fn place(flow: &MethodFlow, index: usize, line: i32) -> Row {
        vec![
            ("className", top_level(flow.owner_name()).replace('/', ".").into()),
            ("fileName", flow.file().into()),
            ("line", line.into()),
            ("firstLine", first_line(flow, index, line).into()),
        ]
    }

    /// A finding at a node; one per rule, class, file, line and detail.
    pub fn add(&mut self, rule: &'static str, flow: &MethodFlow, index: usize, detail: String, extra: Row) {
        let class_name = top_level(flow.owner_name()).replace('/', ".");
        let line = flow.line(index);
        let key = [rule, &class_name, flow.file(), &line.to_string(), &detail].join("\0");
        if flow.external || line <= 0 || !self.seen.insert(key) {
            return;
        }
        let mut entry: Row = vec![("rule", rule.into())];
        entry.extend(Report::place(flow, index, line));
        entry.extend([("method", flow.name().into()), ("detail", detail.into())]);
        entry.extend(extra);
        self.violations.push(entry);
    }

    /// Whether a rule has a finding on the line of a node.
    pub fn reported(&self, rule: &str, flow: &MethodFlow, index: usize) -> bool {
        let class_name = top_level(flow.owner_name()).replace('/', ".");
        let place = [
            ("rule", Value::from(rule)),
            ("className", class_name.into()),
            ("line", flow.line(index).into()),
        ];
        self.violations
            .iter()
            .any(|entry| place.iter().all(|member| entry.contains(member)))
    }

    /// A class file that could not be read; one of a library is only named in the log.
    pub fn skip(&mut self, origin: String, external: bool) {
        eprintln!("Effects skipped {origin}: {UNREAD}");
        if !external {
            self.skipped += 1;
            self.unread.push(origin);
        }
    }

    /// A call a rule looked at: `owned` when the rule reports such calls, exempt otherwise.
    pub fn cover(&mut self, rule: &'static str, flow: &MethodFlow, index: usize, kind: &str, form: &str, owned: bool) {
        self.fact(
            rule,
            flow,
            index,
            vec![
                ("kind", kind.into()),
                ("form", form.into()),
                ("verdict", if owned { "owned" } else { "exempt" }.into()),
            ],
        );
    }

    pub fn cover_quiet(&mut self, rule: &'static str, flow: &MethodFlow, index: usize, form: &str, open: &[String]) {
        if open.is_empty() {
            return self.cover(rule, flow, index, "none", form, false);
        }
        self.fact(
            rule,
            flow,
            index,
            vec![
                ("kind", "none".into()),
                ("form", form.into()),
                ("verdict", "unsettled".into()),
                ("bodies", open.into()),
            ],
        );
    }

    fn fact(&mut self, rule: &'static str, flow: &MethodFlow, index: usize, answer: Row) {
        let line = flow.line(index);
        if flow.external || line <= 0 {
            return;
        }
        let mut fact: Row = vec![("rule", rule.into())];
        fact.extend(Report::place(flow, index, line));
        fact.extend(answer);
        let mut key = String::from("covered\0");
        row(&mut key, &fact);
        if self.seen.insert(key) {
            self.covered.push(fact);
        }
    }

    pub fn note(&mut self, key: &'static str, members: Row) {
        self.notes.push((key, members));
    }

    pub fn to_json(&self) -> String {
        let hand_backs = self
            .unread
            .iter()
            .map(|file| report::fact_hand_back(file, report::Reason::Unparsed, Some(UNREAD)))
            .collect();
        let header = report::facts("effects", hand_backs, Value::Null).to_string();
        let mut out = format!(
            "{},\"classes\":{},\"skipped\":{},\"unreadableLibraries\":{}",
            &header[..header.len() - 1],
            self.classes,
            self.skipped,
            self.unreadable_libraries
        );
        for (key, members) in &self.notes {
            write!(out, ",\"{key}\":").expect("writing to a string");
            row(&mut out, members);
        }
        out.push_str(",\"covered\":[");
        for (at, fact) in self.covered.iter().enumerate() {
            out.push_str(if at == 0 { "" } else { "," });
            row(&mut out, fact);
        }
        out.push_str("],\"violations\":[");
        for (at, entry) in self.violations.iter().enumerate() {
            out.push_str(if at == 0 { "\n" } else { ",\n" });
            row(&mut out, entry);
        }
        out.push_str("\n]}\n");
        out
    }
}
