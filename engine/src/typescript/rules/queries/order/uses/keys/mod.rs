//! `keys/column-facts.mts`: what the conditions of a query, or of a partial index, say about single columns.
mod drizzle;
mod filter;
mod sql;

pub use drizzle::{UniqueKey, unique_keys};
pub use filter::{comparison_facts, condition_facts};

use crate::typescript::rules::database::modules::ModuleScope;
use crate::typescript::rules::security_values::{call_name, member_name, resolve_constant, string_value, unwrapped};
use crate::typescript::rules::support::view::{Node, Value};
use regex::{Captures, Regex};
use std::sync::LazyLock;

const COLUMN_CALLS: [&str; 4] = ["ref", "col", "column", "raw"];
const LIST_OPERATORS: [&str; 14] = [
    "Any", "ArrayOverlap", "Between", "ILike", "In", "IsNull", "LessThan", "LessThanOrEqual", "Like", "MoreThan", "MoreThanOrEqual", "Not", "Or", "Raw",
];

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

    fn is_value(&self, node: Option<Node>) -> bool {
        let Some(target) = node.map(unwrapped).filter(|target| !target.is("ArrayExpression")) else { return false };
        if target.is("CallExpression") {
            return call_name(target).is_none_or(|name| !COLUMN_CALLS.contains(&name.as_str()) && !LIST_OPERATORS.contains(&name.as_str()));
        }
        let owner = target.node("object").filter(|_| target.is("MemberExpression")).and_then(|object| self.source(object));
        owner.is_none() || !self.known.contains(&owner)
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
