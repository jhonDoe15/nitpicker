//! A rule ready to run. Each distinct rule (`prepared`) is parsed once, and every worker thread runs a copy of the
//! result.
use super::super::coded;
use super::super::xpath::parse::Expr;
use super::super::xpath::value::{Bound, Env, Item, Seq};
use super::{Written, shared_concept};
use std::collections::BTreeMap;

pub struct Compiled {
    pub name: String,
    pub message: String,
    pub port: Option<coded::Port>,
    /// UnnecessaryWarningSuppression: runs after every other rule of a file.
    pub last: bool,
    pub values: BTreeMap<String, String>,
    pub query: Result<Expr, String>,
    pub suppress: Option<Result<Expr, String>>,
    pub properties: Env,
}

impl Compiled {
    pub fn new(rule: &Written, query: Result<Expr, String>, suppress: Option<Result<Expr, String>>) -> Compiled {
        Compiled {
            name: rule.name.clone(),
            message: rule.message.clone(),
            port: coded::port(&rule.port).or_else(|| shared_concept(rule)),
            last: rule.port == coded::suppressions::CLASS,
            values: rule
                .properties
                .iter()
                .map(|(name, property)| (name.clone(), property.value.clone()))
                .collect(),
            query,
            suppress,
            properties: bound(rule),
        }
    }
}

/// The properties of a rule as the variables its query reads.
fn bound(rule: &Written) -> Env {
    rule.properties
        .values()
        .enumerate()
        .map(|(slot, property)| {
            let value = match property.kind.as_str() {
                "Boolean" => Item::Flag(property.value.trim() == "true"),
                "Integer" | "Long" => Item::Whole(property.value.trim().parse().unwrap_or(0)),
                // A list is a sequence of its entries, written with commas between them.
                kind if kind.starts_with("List[") => {
                    let entries = property
                        .value
                        .split(',')
                        .map(str::trim)
                        .filter(|entry| !entry.is_empty());
                    return (slot as u32, Bound::Now(Seq::from(entries.map(Item::text).collect())));
                }
                _ => Item::text(&property.value),
            };
            (slot as u32, Bound::Now(Seq::One(value)))
        })
        .collect()
}
