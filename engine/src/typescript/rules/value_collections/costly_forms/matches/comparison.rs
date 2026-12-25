//! `comparison.mts`: which keys of an item a callback compares with values from outside.
use super::super::runs::{equality_sides, returned_expression};
use crate::typescript::rules::repeated_runs::{is_function, member_name, unwrapped};
use crate::typescript::rules::repeated_work::reads_name;
use crate::typescript::rules::support::view::Node;

const FLAGS: &[&str] = &[
    "active", "checked", "deleted", "disabled", "done", "enabled", "ok", "selected", "visible",
];

fn is_flag(name: &str) -> bool {
    let named = |prefix: &str| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase()))
    };
    FLAGS.contains(&name) || named("is") || named("has")
}

fn compares_flags(key: &str, other: Node) -> bool {
    let value = unwrapped(other);
    let name = value.is("MemberExpression").then(|| member_name(value)).flatten();
    is_flag(key.rsplit('.').next().unwrap_or(key)) && name.is_some_and(|name| is_flag(&name))
}

const KEY_STEPS: &[&str] = &[
    "getTime",
    "toISOString",
    "toLowerCase",
    "toString",
    "toUpperCase",
    "trim",
    "valueOf",
];

pub struct Comparison<'v> {
    pub keys: Vec<String>,
    pub compared: Vec<Node<'v>>,
}

pub enum Item<'t> {
    Named(String),
    Element {
        text: &'t str,
        element: String,
        counter: String,
    },
    Destructured(Vec<(String, String)>),
}

impl Item<'_> {
    fn is_item(&self, node: Node) -> bool {
        match self {
            Item::Named(name) => node.is("Identifier") && node.name().as_deref() == Some(name.as_str()),
            Item::Element { text, element, .. } => text[node.start() as usize..node.end() as usize] == *element,
            Item::Destructured(bindings) => {
                node.is("Identifier")
                    && bindings
                        .iter()
                        .any(|(name, _)| node.name().as_deref() == Some(name.as_str()))
            }
        }
    }

    fn member_keys(&self, node: Node) -> Option<Vec<String>> {
        let value = unwrapped(node);
        if self.is_item(value) {
            return Some(Vec::new());
        }
        if !value.is("MemberExpression") {
            return None;
        }
        let mut keys = self.member_keys(value.node("object")?)?;
        keys.push(member_name(value)?);
        Some(keys)
    }

    fn plain_key(&self, node: Node) -> Option<String> {
        let keys = self.member_keys(node)?;
        let Item::Destructured(bindings) = self else {
            return (!keys.is_empty()).then(|| keys.join("."));
        };
        let mut root = unwrapped(node);
        while root.is("MemberExpression") {
            root = unwrapped(root.node("object")?);
        }
        let name = root.name()?;
        let key = bindings.iter().rev().find(|(bound, _)| *bound == name)?.1.clone();
        Some(std::iter::once(key).chain(keys).collect::<Vec<_>>().join("."))
    }

    pub fn key_of(&self, node: Node) -> Option<String> {
        let value = unwrapped(node);
        if !value.is("CallExpression") || !value.list("arguments").is_empty() {
            return self.plain_key(value);
        }
        let callee = unwrapped(value.node("callee")?);
        if !callee.is("MemberExpression") {
            return None;
        }
        let step = member_name(callee).filter(|step| KEY_STEPS.contains(&step.as_str()))?;
        Some(format!("{}.{step}()", self.key_of(callee.node("object")?)?))
    }

    pub fn is_used_by(&self, node: Node) -> bool {
        match self {
            Item::Named(name) => reads_name(node, name),
            Item::Element { counter, .. } => reads_name(node, counter),
            Item::Destructured(bindings) => bindings.iter().any(|(name, _)| reads_name(node, name)),
        }
    }
}

fn pattern_bindings(pattern: Node, prefix: &str, found: &mut Vec<(String, String)>) {
    for property in pattern.nodes("properties") {
        if !property.is("Property") || property.flag("computed") {
            continue;
        }
        let Some(key) = property
            .node("key")
            .filter(|key| key.is("Identifier"))
            .and_then(|key| key.name())
        else {
            continue;
        };
        let Some(value) = property.node("value") else { continue };
        if value.is("ObjectPattern") {
            pattern_bindings(value, &format!("{prefix}{key}."), found);
        } else if let Some(name) = value.name().filter(|_| value.is("Identifier")) {
            found.push((name.into_owned(), format!("{prefix}{key}")));
        }
    }
}

pub fn item_of<'t>(binding: Option<Node>) -> Option<Item<'t>> {
    let binding = binding?;
    if binding.is("Identifier") {
        return binding.name().map(|name| Item::Named(name.into_owned()));
    }
    if !binding.is("ObjectPattern") {
        return None;
    }
    let mut bindings = Vec::new();
    pattern_bindings(binding, "", &mut bindings);
    Some(Item::Destructured(bindings))
}

pub fn is_constant_value(node: Node) -> bool {
    let value = unwrapped(node);
    value.is("Literal") || (value.is("TemplateLiteral") && value.list("expressions").is_empty())
}

fn conjuncts<'v>(node: Node<'v>, found: &mut Vec<Node<'v>>) {
    let value = unwrapped(node);
    if value.is("LogicalExpression") && value.text("operator").as_deref() == Some("&&") {
        for side in ["left", "right"] {
            if let Some(side) = value.node(side) {
                conjuncts(side, found);
            }
        }
    } else {
        found.push(value);
    }
}

fn match_sides<'v>(item: &Item, left: Node<'v>, right: Node<'v>) -> Option<(String, Node<'v>)> {
    let candidates = [(item.key_of(left), right), (item.key_of(right), left)];
    let (key, other) = candidates
        .into_iter()
        .find(|(key, side)| key.is_some() && !item.is_used_by(*side))?;
    if is_constant_value(other) {
        None
    } else {
        key.map(|key| (key, other))
    }
}

pub fn sides_comparison<'v>(item: &Item, left: Node<'v>, right: Node<'v>) -> Option<Comparison<'v>> {
    let (key, other) = match_sides(item, left, right).filter(|(key, other)| !compares_flags(key, *other))?;
    Some(Comparison {
        keys: vec![key],
        compared: vec![other],
    })
}

pub fn comparison_in<'v>(item: &Item, expression: Node<'v>) -> Option<Comparison<'v>> {
    let mut parts = Vec::new();
    conjuncts(expression, &mut parts);
    let mut comparison = Comparison {
        keys: Vec::new(),
        compared: Vec::new(),
    };
    let mut only_flags = true;
    for part in parts {
        let (left, right) = equality_sides(Some(part))?;
        let (key, other) = match_sides(item, left, right)?;
        only_flags &= compares_flags(&key, other);
        comparison.keys.push(key);
        comparison.compared.push(other);
    }
    (!only_flags).then_some(comparison)
}

pub fn callback_comparison(callback: Node) -> Option<Comparison> {
    if !is_function(callback) {
        return None;
    }
    let item = item_of(callback.list("params").first().copied().flatten())?;
    comparison_in(&item, returned_expression(Some(callback))?)
}
