//! `keys/column-facts.mts`: what the conditions of a query, or of a partial index, say about single columns.
mod branches;
mod drizzle;
mod filter;
mod helper;
mod sql;

pub use branches::{Branches, holds_in_each_branch};
pub use drizzle::{UniqueKey, id_key, unique_keys};
pub use filter::{comparison_facts, condition_facts};
use helper::read_helper;

use super::tables::declared_label;
use crate::typescript::rules::queries::order::texts::cooked;
use crate::typescript::rules::security_values::{
    call_name, defs, member_name, resolve_constant, static_key, string_value, unwrapped,
};
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};
use regex::{Captures, Regex};
use std::sync::LazyLock;

const NO_VALUE_CALLS: [&str; 19] = [
    "all",
    "any",
    "arrayoverlap",
    "between",
    "col",
    "column",
    "ilike",
    "in",
    "isnull",
    "lessthan",
    "lessthanorequal",
    "like",
    "morethan",
    "morethanorequal",
    "not",
    "or",
    "raw",
    "ref",
    "some",
];

static SEVERAL_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)(?:all|any|some)(?-u:\b)").expect("pattern"));
static COLUMN_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:([0-9A-Za-z_.]+)\.)?([0-9A-Za-z_]+)$").expect("pattern"));
static WORD_START: LazyLock<Regex> = LazyLock::new(|| Regex::new("_+([A-Za-z0-9])").expect("pattern"));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Value,
    Listed,
    Null,
    Set,
    NoneOf,
}

/// `texts` are the values as they are written, and empty when one of them is not known.
#[derive(Clone, Debug)]
pub struct Fact {
    pub column: String,
    pub kind: Kind,
    pub texts: Vec<String>,
}

#[derive(Clone)]
pub struct Column {
    pub owner: Option<String>,
    pub name: Option<String>,
}

/// What a call gives to a parameter of the helper function that is read.
#[derive(Clone)]
pub struct Passed {
    pub label: String,
    pub column: Option<Column>,
    pub value: bool,
    /// Whether it can be `undefined` or `null`, which are no value in the filter object of a query.
    pub optional: bool,
    pub texts: Vec<String>,
}

/// The table whose columns are read, and the tables whose columns are no fixed values. A table declaration has no
/// `module`: its conditions name their own columns only.
pub struct Tables<'c, 'a, 's> {
    pub module: Option<Module<'c, 'a, 's>>,
    pub passed: Vec<(String, Passed)>,
    pub depth: usize,
    pub branches: Option<&'c Branches>,
    /// The calls of the helper functions that are read, which tell their conditions apart.
    pub within: String,
    pub wanted: Option<String>,
    pub known: Vec<Option<String>>,
}

/// `columnKey`: `team_id` and `teamId` are one column.
pub fn column_key(name: &str) -> String {
    WORD_START
        .replace_all(name, |found: &Captures| found[1].to_ascii_uppercase())
        .into_owned()
}

fn is_owned_by(owner: Option<&str>, wanted: Option<&str>) -> bool {
    owner.is_none() || wanted.is_none() || owner == wanted
}

/// `innerNodes`: what a value is made of, or nothing for a call or SQL text that stands for a column or several values.
fn inner_nodes(node: Node) -> Option<Vec<Node>> {
    match node.kind() {
        "CallExpression" if names_no_value(node) => None,
        "CallExpression" => Some(node.nodes("arguments")),
        "ObjectExpression" => {
            let properties = node.nodes("properties").into_iter();
            Some(
                properties
                    .filter_map(|property| property.node(if property.is("Property") { "value" } else { "argument" }))
                    .collect(),
            )
        }
        "ArrayExpression" => Some(node.nodes("elements")),
        "ConditionalExpression" => Some(
            ["consequent", "alternate"]
                .into_iter()
                .filter_map(|branch| node.node(branch))
                .collect(),
        ),
        "LogicalExpression" => Some(
            ["left", "right"]
                .into_iter()
                .filter_map(|side| node.node(side))
                .collect(),
        ),
        "SpreadElement" => Some(node.node("argument").into_iter().collect()),
        "MemberExpression" => Some(
            node.node("object")
                .filter(|object| object.is("MemberExpression"))
                .into_iter()
                .collect(),
        ),
        "TaggedTemplateExpression" => {
            let template = node.node("quasi")?;
            let several = template
                .nodes("quasis")
                .into_iter()
                .any(|quasi| SEVERAL_TEXT.is_match(&cooked(quasi)));
            if several {
                None
            } else {
                Some(template.nodes("expressions"))
            }
        }
        _ => Some(Vec::new()),
    }
}

fn names_no_value(call: Node) -> bool {
    call_name(call).is_some_and(|name| NO_VALUE_CALLS.contains(&name.to_ascii_lowercase().as_str()))
}

impl<'s> Tables<'_, '_, 's> {
    /// `passedAs`.
    fn passed_as(&self, node: Node) -> Option<&Passed> {
        let name = node.name().filter(|_| node.is("Identifier"))?;
        self.passed
            .iter()
            .find(|(parameter, _)| *parameter == name)
            .map(|(_, passed)| passed)
    }

    fn resolved(&self, node: Node<'s>) -> Node<'s> {
        unwrapped(
            self.module
                .and_then(|module| resolve_constant(module.scopes, Some(node)))
                .unwrap_or(node),
        )
    }

    /// `labelOf`.
    fn label_of(&self, node: Node) -> Option<String> {
        let target = unwrapped(node);
        let declared = || self.module.map(|module| declared_label(module, target));
        self.passed_as(target)
            .map(|passed| passed.label.clone())
            .or_else(declared)
    }

    pub fn column_of(&self, node: Option<Node>) -> Option<Column> {
        let target = unwrapped(node?);
        if let Some(text) = string_value(Some(target)) {
            let found = COLUMN_TEXT.captures(&text)?;
            return Some(Column {
                owner: found.get(1).map(|owner| owner.as_str().to_string()),
                name: found.get(2).map(|name| name.as_str().to_string()),
            });
        }
        if let Some(passed) = self.passed_as(target) {
            return passed.column.clone();
        }
        if target.is("Identifier") {
            return self.wanted.as_ref().and_then(|_| self.taken_column(target));
        }
        let object = target.node("object").filter(|_| target.is("MemberExpression"))?;
        Some(Column {
            owner: self.label_of(object),
            name: member_name(target),
        })
    }

    /// `takenColumn`: the column that `const { code } = invites` names.
    fn taken_column(&self, node: Node) -> Option<Column> {
        let found = defs(self.module?.scopes, Some(node).filter(|node| node.is("Identifier"))?);
        let [definition] = found.as_slice() else { return None };
        let init = definition
            .node
            .node("init")
            .filter(|_| definition.kind == DefKind::Variable)?;
        let pattern = definition.node.node("id").filter(|id| id.is("ObjectPattern"))?;
        let property = pattern
            .nodes("properties")
            .into_iter()
            .find(|property| property.is("Property") && property.node("value") == Some(definition.name))?;
        Some(Column {
            owner: self.module.map(|module| declared_label(module, unwrapped(init))),
            name: static_key(property),
        })
    }

    pub fn own_column(&self, node: Option<Node>) -> Option<String> {
        let column = self.column_of(node)?;
        column
            .name
            .filter(|_| is_owned_by(column.owner.as_deref(), self.wanted.as_deref()))
            .map(|name| column_key(&name))
    }

    fn is_open(&self, node: Node) -> bool {
        let owner = node
            .node("object")
            .filter(|_| node.is("MemberExpression"))
            .map(unwrapped);
        let named = Some(node).filter(|_| owner.is_some() || node.is("Identifier"));
        let taken = self.taken_column(node).and_then(|column| column.owner);
        (taken.is_some() && self.known.contains(&taken))
            || named.into_iter().chain(owner).any(|name| {
                let label = self.label_of(name);
                self.passed_as(name).is_some_and(|passed| !passed.value)
                    || (label.is_some() && self.known.contains(&label))
            })
    }

    /// `calledPart`.
    fn read_called<T>(&self, node: Node<'s>, read: impl FnOnce(&Tables<'_, '_, '_>, Node) -> T) -> Option<T> {
        if node.is("CallExpression") && !names_no_value(node) {
            read_helper(self, node, read)
        } else {
            None
        }
    }

    /// `isClosed`: whether a part reads no column of a table that can still give several rows.
    fn is_closed(&self, node: Node<'s>) -> bool {
        let mut pending = vec![node];
        let mut next = 0;
        while let Some(current) = pending.get(next).copied() {
            next += 1;
            let target = self.resolved(current);
            let Some(inner) =
                inner_nodes(target).filter(|_| !self.is_open(unwrapped(current)) && !self.is_open(target))
            else {
                return false;
            };
            if self.read_called(target, |inside, returned| inside.is_closed(returned)) == Some(false) {
                return false;
            }
            for part in inner {
                if !pending.contains(&part) {
                    pending.push(part);
                }
            }
        }
        true
    }

    fn is_array(&self, node: Node<'s>) -> bool {
        let target = self.resolved(node);
        self.read_called(target, |inside, returned| inside.is_array(returned))
            .unwrap_or_else(|| target.is("ArrayExpression"))
    }

    /// `isValue`: one value, which reads no column of a table that can still give several rows.
    fn is_value(&self, node: Option<Node<'s>>) -> bool {
        node.is_some_and(|node| !self.is_array(node) && self.is_closed(node))
    }

    /// `isOptional`.
    fn is_optional(&self, node: Node<'s>) -> bool {
        let target = self.resolved(node);
        let nothing =
            target.is("Identifier") && target.name().as_deref() == Some("undefined") || target.is_null_value();
        if nothing || self.passed_as(target).is_some_and(|passed| passed.optional) {
            return true;
        }
        let ways = match target.kind() {
            "ConditionalExpression" => ["consequent", "alternate"],
            "LogicalExpression" => ["left", "right"],
            _ => return self.read_called(target, |inside, returned| inside.is_optional(returned)) == Some(true),
        };
        ways.into_iter()
            .filter_map(|way| target.node(way))
            .any(|way| self.is_optional(way))
    }

    fn value_texts(&self, node: Option<Node<'s>>) -> Vec<String> {
        let Some(target) = node.map(|node| self.resolved(node)) else {
            return Vec::new();
        };
        if let Some(passed) = self.passed_as(target) {
            return passed.texts.clone();
        }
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
        Some(Fact {
            column,
            kind: Kind::Value,
            texts: self.value_texts(value),
        })
    }
}
