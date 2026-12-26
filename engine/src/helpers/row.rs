use super::{Declared, Source, Traits, Visibility, names, tokens};
use crate::near::canonical::canonical_tree;
use crate::near::keys::{Bound, KeyMode, digest, key_of};
use crate::near::tree::{Node, Tree, contains, from_unit, make, none, pre_order};
use crate::near::units::{TreeNode, Unit};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BodyShape {
    Logic,
    Forward,
    Constant,
    FieldRead,
}

#[derive(Clone, Serialize)]
pub struct Row {
    pub id: String,
    pub file: String,
    pub name: String,
    pub line: u32,
    pub end: u32,
    pub parameters: Vec<Option<String>>,
    pub result: Option<String>,
    pub key: String,
    #[serde(rename = "exactKey")]
    pub exact_key: String,
    pub origins: Vec<String>,
    pub operations: usize,
    #[serde(skip)]
    pub reads: usize,
    pub distinct: bool,
    pub shape: BodyShape,
    pub visibility: Visibility,
    #[serde(rename = "exportedAs")]
    pub exported_as: Vec<String>,
    pub owner: Option<String>,
    #[serde(flatten)]
    pub traits: Traits,
    #[serde(skip)]
    pub tree: Tree,
    #[serde(skip)]
    pub names: Vec<String>,
    #[serde(skip)]
    pub returns: Option<String>,
}

const KEYED: KeyMode<'static> = KeyMode {
    bound: Bound::Number,
    values: true,
    parameters: None,
};
const OPERATIONS: &[&str] = &[
    "call",
    "new",
    "binary",
    "unary",
    "index",
    "conditional",
    "assign",
    "update",
];

fn text_of(node: &TreeNode) -> Option<String> {
    node.value.clone().filter(|_| node.kind == "type")
}

fn bound_names(node: &TreeNode, found: &mut HashSet<String>) {
    if node.kind == "name" && node.binding == Some("bound") {
        found.extend(node.text.clone().or_else(|| node.value.clone()));
    }
    for child in &node.children {
        bound_names(child, found);
    }
}

fn parameter_name(parameter: &TreeNode) -> String {
    let target = parameter.children.get(1);
    target
        .and_then(|name| name.text.clone().or_else(|| name.value.clone()))
        .unwrap_or_default()
}

fn resolved(node: &TreeNode, source: &Source, scope: Option<&str>) -> TreeNode {
    let mut out = node.clone();
    let written = node.text.as_ref().or(node.value.as_ref());
    let found = match node.kind {
        "name" if node.binding == Some("free") => written.and_then(|name| names::path(source, scope, name)),
        "member" => node.value.as_deref().and_then(|name| names::member(source, name)),
        _ => None,
    };
    out.value = found.or_else(|| node.value.clone());
    out.children = node
        .children
        .iter()
        .map(|child| resolved(child, source, scope))
        .collect();
    out
}

fn distinct(node: &Node) -> bool {
    let literal = node.is("literal") && !matches!(node.literal.as_deref(), Some("boolean" | "null"));
    let named = node.is("member") || (node.is("name") && !node.is_bound());
    literal || named
}

fn shape(body: &Node) -> BodyShape {
    let [only] = body.children.as_slice() else {
        return BodyShape::Logic;
    };
    let value = if only.is("return") || only.is("evaluate") {
        only.child(0)
    } else {
        only
    };
    if value.is("literal") || value.is("name") {
        return BodyShape::Constant;
    }
    if value.is("member") && value.child(0).category() == "expression" && value.child(0).children.is_empty() {
        return BodyShape::FieldRead;
    }
    let plain = |node: &std::sync::Arc<Node>| node.is_bound() || node.is("literal") || node.is("this");
    let simple = |node: &std::sync::Arc<Node>| !contains(node, &|inner| inner.is("call"), &|_| false);
    let forwards = (value.is("call") || value.is("new"))
        && value.children.first().is_some_and(simple)
        && value.children.iter().skip(1).all(plain);
    if forwards { BodyShape::Forward } else { BodyShape::Logic }
}

pub fn canonical(source: &Source, unit: &Unit) -> Tree {
    let scope = names::fallback(source, &unit.name);
    canonical_tree(from_unit(&resolved(&unit.tree, source, scope.as_deref()))).tree
}

fn row(source: &Source, text: &[&str], unit: &Unit, declared: &Declared) -> Option<Row> {
    let tree = canonical(source, unit);
    let [_, parameters, _] = unit.tree.children.as_slice() else {
        return None;
    };
    let names: Vec<String> = parameters.children.iter().map(parameter_name).collect();
    let mut bound = HashSet::new();
    bound_names(&unit.tree, &mut bound);
    let (start, end) = (unit.start?, unit.end?);
    let lines = text.iter().skip(start as usize - 1).take((end - start) as usize + 1);
    let written = lines.copied().collect::<Vec<_>>().join("\n");
    let fallback = names::fallback(source, &unit.name);
    let body = tokens::body(
        &tokens::Scope {
            source,
            fallback,
            bound: &bound,
            parameters: &names,
        },
        &written,
    );
    let types: Vec<Option<String>> = parameters
        .children
        .iter()
        .map(|parameter| parameter.children.first().and_then(text_of))
        .collect();
    let mut nodes = Vec::new();
    pre_order(&tree, &mut nodes);
    let operations = nodes.iter().filter(|node| OPERATIONS.contains(&&*node.kind)).count();
    let block = tree.children.get(2)?;
    let compared = make("function", vec![none(), tree.children.get(1)?.clone(), block.clone()]);
    let mut inner = Vec::new();
    pre_order(block, &mut inner);
    let modifiers = unit.tree.value.as_deref().unwrap_or("");
    let scope = names::fallback(source, &unit.name);
    let qualified = |written: &str| names::qualified(source, scope.as_deref(), written);
    let resolved: Vec<Option<String>> = types.iter().map(|one| one.as_deref().map(qualified)).collect();
    let signature = format!(
        "{resolved:?}|{:?}|{modifiers}|{}",
        body.origins,
        qualified(&declared.extra)
    );
    let returns = unit
        .tree
        .children
        .first()
        .and_then(text_of)
        .map(|written| qualified(&written));
    let uses_this = inner.iter().any(|node| node.is("this"));
    let mut traits = declared.traits.clone();
    traits.instance |= uses_this;
    Some(Row {
        id: format!("{}#{}", source.file, declared.unit),
        file: source.file.clone(),
        name: declared.name.clone(),
        line: declared.line,
        end,
        result: unit.tree.children.first().and_then(text_of),
        key: digest(&format!("{}|{signature}", key_of(&compared, &KEYED))),
        exact_key: digest(&format!("{}|{signature}", body.key)),
        parameters: types,
        origins: body.origins.into_iter().collect(),
        operations,
        reads: inner.iter().filter(|node| node.is("member")).count(),
        distinct: inner.iter().any(|node| distinct(node)),
        shape: shape(block),
        visibility: declared.visibility,
        exported_as: declared.exported_as.clone(),
        owner: declared.owner.clone(),
        traits,
        tree: block.clone(),
        names,
        returns,
    })
}

pub fn rows(source: &Source) -> Vec<Row> {
    let mut starting: HashMap<u32, usize> = HashMap::new();
    source
        .units
        .iter()
        .for_each(|(_, declared)| *starting.entry(declared.line).or_default() += 1);
    let text: Vec<&str> = source.text.lines().collect();
    let alone = source
        .units
        .iter()
        .filter(|(_, declared)| starting[&declared.line] == 1);
    alone
        .filter_map(|(unit, declared)| row(source, &text, unit, declared))
        .collect()
}
