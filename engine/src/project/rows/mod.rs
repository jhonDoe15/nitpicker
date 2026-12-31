//! What a runner reports: rows, in the form and order nitpicker reads them from an analyzer.
mod groups;
pub mod ruled;
#[cfg(test)]
mod tests;

use super::exceptions::{Exceptions, offer_exception};
use groups::grouped;
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::io::{self, Write};

/// From this many items on, a list is written with an item on each line.
const LINES_FROM: usize = 256;
const WHOLE: f64 = 1e15;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Classification {
    Enforceable,
    Descriptive,
    ToolError,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Metric {
    pub name: String,
    #[serde(serialize_with = "as_javascript")]
    pub value: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_line: Option<usize>,
}

/// What a finding is recognised by when its identity has changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    pub key: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_keys: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub move_key: Option<String>,
}

/// What a run on a change compares with the base of a finding that measures something: it fails only when the value
/// grew. `{base}` in a text stands for the value there.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ratchet {
    pub key: String,
    pub value: usize,
    pub worse_message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worse_allowed_form: Option<String>,
    pub held_message: String,
    /// The key of a function by its first line, for one that got another place or name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declaration_key: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub path_is_folder: bool,
    /// How many files the folder of the finding holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder_files: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    /// The analyzer's name when the row does not say another.
    pub tool: String,
    pub rule: String,
    pub path: String,
    pub identity: String,
    pub message: String,
    pub classification: Classification,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metric: Option<Metric>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// What the finding rests on, for a run on a change to tell what moved it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<Value>,
    #[serde(rename = "allowedForm", skip_serializing_if = "Option::is_none")]
    pub allowed_form: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratchet: Option<Ratchet>,
}

/// A number as `JSON.stringify` writes it: a whole one without a fraction.
fn as_javascript<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    if value.fract() == 0.0 && value.abs() < WHOLE {
        serializer.serialize_i64(*value as i64)
    } else {
        serializer.serialize_f64(*value)
    }
}

impl Row {
    fn new(classification: Classification, [rule, path, identity, message]: [String; 4]) -> Row {
        Row {
            tool: String::new(),
            rule,
            path,
            identity,
            message,
            classification,
            metric: None,
            symbol: None,
            labels: Vec::new(),
            anchor: None,
            location: None,
            cause: None,
            allowed_form: None,
            ratchet: None,
        }
    }

    pub fn enforceable(
        rule: impl Into<String>,
        path: impl Into<String>,
        identity: impl Into<String>,
        message: impl Into<String>,
    ) -> Row {
        let parts = [rule.into(), path.into(), identity.into(), message.into()];
        Row::new(Classification::Enforceable, parts)
    }

    pub fn descriptive(
        rule: impl Into<String>,
        path: impl Into<String>,
        identity: impl Into<String>,
        message: impl Into<String>,
    ) -> Row {
        let parts = [rule.into(), path.into(), identity.into(), message.into()];
        Row::new(Classification::Descriptive, parts)
    }

    /// A check that could not run.
    pub fn tool_error(rule: &str, problem: &str) -> Row {
        let message = format!("{rule} could not run: {problem}");
        Row::new(
            Classification::ToolError,
            [rule.into(), ".".into(), rule.into(), message],
        )
    }

    pub fn metric(mut self, name: impl Into<String>, value: f64) -> Row {
        self.metric = Some(Metric {
            name: name.into(),
            value,
        });
        self
    }

    pub fn symbol(mut self, symbol: impl Into<String>) -> Row {
        self.symbol = Some(symbol.into());
        self
    }

    pub fn line(self, line: usize) -> Row {
        self.at(Location {
            line,
            ..Location::default()
        })
    }

    pub fn at(mut self, location: Location) -> Row {
        self.location = Some(location);
        self
    }

    pub fn cause(mut self, cause: &impl Serialize) -> Row {
        self.cause = Some(serde_json::json!(cause));
        self
    }

    pub fn allowed_form(mut self, form: impl Into<String>) -> Row {
        self.allowed_form = Some(form.into());
        self
    }

    pub fn ratchet(mut self, ratchet: Ratchet) -> Row {
        self.ratchet = Some(ratchet);
        self
    }

    pub fn anchor(mut self, anchor: Anchor) -> Row {
        self.anchor = Some(anchor);
        self
    }
}

#[derive(Serialize)]
struct Note {
    tool: String,
    message: String,
}

/// The rows of one runner. The steps of a runner give theirs back and the runner adds them in its own order.
pub struct Report {
    analyzer: String,
    records_metrics: bool,
    rows: Vec<Row>,
    failures: Vec<Row>,
    notes: Vec<Note>,
}

impl Report {
    pub fn new(analyzer: &str, records_metrics: bool) -> Report {
        Report {
            analyzer: analyzer.to_string(),
            records_metrics,
            rows: Vec::new(),
            failures: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn named(&self, mut row: Row) -> Row {
        if row.tool.is_empty() {
            row.tool.clone_from(&self.analyzer);
        }
        row
    }

    /// Adds a finding, or a metric when the project records them.
    pub fn add(&mut self, row: Row) {
        let dropped = row
            .metric
            .as_ref()
            .is_some_and(|metric| !self.records_metrics || !metric.value.is_finite());
        if !dropped {
            self.rows.push(self.named(row));
        }
    }

    /// Adds a check that failed, after all findings. No exception accepts it.
    pub fn fail(&mut self, row: Row) {
        self.failures.push(self.named(row));
    }

    /// Says what a run left out.
    pub fn note(&mut self, message: impl Into<String>) {
        self.notes.push(Note {
            tool: self.analyzer.clone(),
            message: message.into(),
        });
    }

    /// Offers an exception in each finding that can have one, leaves out what the project accepts and writes the rest.
    pub fn write(mut self, exceptions: &Exceptions, out: &mut impl Write) -> io::Result<()> {
        self.rows.iter_mut().for_each(offer_exception);
        self.rows.retain(|row| !exceptions.accept(row));
        self.rows.append(&mut self.failures);
        let entries = grouped(&self.rows);
        let end = if entries.len() < LINES_FROM { "" } else { "\n" };
        write!(out, "{{{end}\"findings\":{end}[{end}")?;
        for (at, entry) in entries.iter().enumerate() {
            if at > 0 {
                write!(out, ",{end}")?;
            }
            serde_json::to_writer(&mut *out, entry)?;
        }
        write!(out, "{end}]")?;
        if !self.notes.is_empty() {
            write!(out, ",{end}\"runNotes\":")?;
            serde_json::to_writer(&mut *out, &self.notes)?;
        }
        writeln!(out, "{end}}}")
    }
}
