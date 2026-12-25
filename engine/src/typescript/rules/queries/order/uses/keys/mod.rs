//! `keys/column-facts.mts`: what the conditions of a query, or of a partial index, say about single columns.
mod drizzle;
mod filter;
mod sql;

pub use drizzle::{UniqueKey, id_key, unique_keys};
pub use filter::{comparison_facts, condition_facts};

use crate::typescript::rules::database::modules::ModuleScope;
use crate::typescript::rules::queries::order::texts::cooked;
use crate::typescript::rules::security_values::{call_name, member_name, resolve_constant, string_value, unwrapped};
use crate::typescript::rules::support::view::{Node, Value};
use regex::{Captures, Regex};
use std::sync::LazyLock;

const NO_VALUE_CALLS: [&str; 19] = [
    "all", "any", "arrayoverlap", "between", "col", "column", "ilike", "in", "isnull", "lessthan", "lessthanorequal", "like", "morethan", "morethanorequal", "not",
    "or", "raw", "ref", "some",
];

static SEVERAL_TEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)(?:all|any|some)(?-u:\b)").expect("pattern"));
static COLUMN_TEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:([0-9A-Za-z_.]+)\.)?([0-9A-Za-z_]+)$").expect("pattern"));
static WORD_START: LazyLock<Regex> = LazyLock::new(|| Regex::new("_+([A-Za-z0-9])").expect("pattern"));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Value,
    Listed,
    Null,
    Set,
}

/// `texts` are the values as they are written, and empty when one of them is not known.
#[derive(Clone, Debug)]
pub struct Fact {
    pub column: String,
    pub kind: Kind,
    pub texts: Vec<String>,
}

pub struct Column {
    pub owner: Option<String>,
    pub name: Option<String>,
}

/// The table whose columns are read, and the tables whose columns are no fixed values. A table declaration has no
/// `module`: its conditions name their own columns only.
pub struct Tables<'m, 'c, 'a, 's> {
    pub module: Option<&'m ModuleScope<'c, 'a, 's>>,
    pub wanted: Option<String>,
    pub known: Vec<Option<String>>,
}

/// `columnKey`: `team_id` and `teamId` are one column.
pub fn column_key(name: &str) -> String {
    WORD_START.replace_all(name, |found: &Captures| found[1].to_ascii_uppercase()).into_owned()
}

fn is_owned_by(owner: Option<&str>, wanted: Option<&str>) -> bool {
    owner.is_none() || wanted.is_none() || owner == wanted
}

/// `valueParts`: what a value is made of, or nothing for a call or SQL text that stands for a column or several values.
fn value_parts(node: Node) -> Option<Vec<Node>> {
    if node.is("CallExpression") {
        let several = call_name(node).is_some_and(|name| NO_VALUE_CALLS.contains(&name.to_ascii_lowercase().as_str()));
        return if several { None } else { Some(node.nodes("arguments")) };
    }
    let Some(template) = node.node("quasi").filter(|_| node.is("TaggedTemplateExpression")) else { return Some(Vec::new()) };
    let several = template.nodes("quasis").into_iter().any(|quasi| SEVERAL_TEXT.is_match(&cooked(quasi)));
    if several { None } else { Some(template.nodes("expressions")) }
}

impl<'s> Tables<'_, '_, '_, 's> {
    fn resolved(&self, node: Node<'s>) -> Node<'s> {
        unwrapped(self.module.and_then(|module| resolve_constant(module.scopes, Some(node))).unwrap_or(node))
    }

    fn source(&self, node: Node) -> Option<String> {
        self.module.map(|module| module.source(unwrapped(node)).to_string())
    }

    pub fn column_of(&self, node: Option<Node>) -> Option<Column> {
        let target = unwrapped(node?);
        if let Some(text) = string_value(Some(target)) {
            let found = COLUMN_TEXT.captures(&text)?;
            return Some(Column { owner: found.get(1).map(|owner| owner.as_str().to_string()), name: found.get(2).map(|name| name.as_str().to_string()) });
        }
        let object = target.node("object").filter(|_| target.is("MemberExpression"))?;
        Some(Column { owner: self.source(object), name: member_name(target) })
    }

    pub fn own_column(&self, node: Option<Node>) -> Option<String> {
        let column = self.column_of(node)?;
        column.name.filter(|_| is_owned_by(column.owner.as_deref(), self.wanted.as_deref())).map(|name| column_key(&name))
    }

    fn is_open_column(&self, node: Node) -> bool {
        let owner = node.node("object").filter(|_| node.is("MemberExpression")).and_then(|object| self.source(object));
        owner.is_some() && self.known.contains(&owner)
    }

    /// `isValue`: one value, which reads no column of a table that can still give several rows.
    fn is_value(&self, node: Option<Node<'s>>) -> bool {
        let Some(target) = node.map(|node| self.resolved(node)).filter(|target| !target.is("ArrayExpression")) else { return false };
        let mut pending = vec![target];
        let mut next = 0;
        while let Some(current) = pending.get(next).copied() {
            next += 1;
            let Some(parts) = value_parts(current).filter(|_| !self.is_open_column(current)) else { return false };
            for part in parts.into_iter().map(|part| self.resolved(part)) {
                if !pending.contains(&part) {
                    pending.push(part);
                }
            }
        }
        true
    }

    fn value_texts(&self, node: Option<Node<'s>>) -> Vec<String> {
        let Some(target) = node.map(|node| self.resolved(node)) else { return Vec::new() };
        let written = string_value(Some(target)).or_else(|| match target.get("value") {
            _ if !target.is("Literal") => None,
            Value::Bool(value) => Some(value.to_string()),
            Value::Number(value) => Some(value.to_string()),
            _ => None,
        });
        written.into_iter().collect()
    }

    pub fn value_fact(&self, column: Option<Node>, value: Option<Node<'s>>) -> Option<Fact> {
        let column = self.own_column(column).filter(|_| self.is_value(value))?;
        Some(Fact { column, kind: Kind::Value, texts: self.value_texts(value) })
    }
}
