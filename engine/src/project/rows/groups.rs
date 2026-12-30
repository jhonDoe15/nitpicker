//! The metrics of one function in one entry: a run has tens of thousands of them, and all but the name, the value
//! and the end of the identity repeat. `shared/report-output/metric-groups.mts` takes them apart again.
use super::{Classification, Location, Metric, Row};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

#[derive(PartialEq, Serialize)]
struct Shared<'r> {
    tool: &'r str,
    rule: &'r str,
    path: &'r str,
    identity: &'r str,
    classification: Classification,
    symbol: &'r str,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<Location>,
}

struct Metrics<'r>(Vec<&'r Metric>);

#[derive(Serialize)]
pub struct Group<'r> {
    #[serde(flatten)]
    shared: Shared<'r>,
    metrics: Metrics<'r>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Entry<'r> {
    Row(&'r Row),
    Group(Group<'r>),
}

impl Serialize for Metrics<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for metric in &self.0 {
            map.serialize_entry(&metric.name, &Value(metric.value))?;
        }
        map.end()
    }
}

struct Value(f64);

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        super::as_javascript(&self.0, serializer)
    }
}

fn is_plain_name(name: &str) -> bool {
    let first = |character: char| character.is_ascii_alphabetic() || "_$".contains(character);
    let later = |character: char| first(character) || character.is_ascii_digit() || ".-".contains(character);
    name.starts_with(first) && name.chars().all(later) && name != "__proto__"
}

fn member(row: &Row) -> Option<(Shared<'_>, &Metric)> {
    let metric = row.metric.as_ref()?;
    let symbol = row.symbol.as_deref()?;
    let identity = row.identity.strip_suffix(metric.name.as_str())?.strip_suffix(':')?;
    let is_plain = row.classification == Classification::Descriptive
        && row.labels.is_empty()
        && row.anchor.is_none()
        && row
            .location
            .is_none_or(|at| at.column.is_none() && at.end_line.is_none())
        && [&row.tool, &row.rule, &row.path].iter().all(|field| !field.is_empty())
        && !symbol.is_empty()
        && !identity.is_empty()
        && is_plain_name(&metric.name)
        && row
            .message
            .strip_prefix(metric.name.as_str())
            .and_then(|rest| rest.strip_prefix(" for "))
            == Some(symbol);
    let shared = Shared {
        tool: &row.tool,
        rule: &row.rule,
        path: &row.path,
        identity,
        classification: row.classification,
        symbol,
        location: row.location,
    };
    is_plain.then_some((shared, metric))
}

pub fn grouped(rows: &[Row]) -> Vec<Entry<'_>> {
    let mut entries: Vec<Entry> = Vec::new();
    for row in rows {
        let Some((shared, metric)) = member(row) else {
            entries.push(Entry::Row(row));
            continue;
        };
        match entries.last_mut() {
            Some(Entry::Group(open))
                if open.shared == shared && open.metrics.0.iter().all(|known| known.name != metric.name) =>
            {
                open.metrics.0.push(metric);
            }
            _ => entries.push(Entry::Group(Group {
                shared,
                metrics: Metrics(vec![metric]),
            })),
        }
    }
    entries
}
