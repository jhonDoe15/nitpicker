//! Our filter on the upstream rule (`rules/wrapped/require-atomic-updates.mts`): a plain assignment stays reported
//! only if its right side reads the place it writes, through the local variables it was computed from.
use super::patterns::{binding_writes, reference_writes};
use super::references::{References, variable_scope_of};
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::syntax::js_number;
use oxc_semantic::SymbolId;
use std::collections::{HashMap, HashSet};

pub(super) const ANY_KEY: &str = "*";
const MAX_KEYS: usize = 16;
const SKIPPED_KEYS: [&str; 4] = ["parent", "typeAnnotation", "typeArguments", "typeParameters"];
const TRANSPARENT: [&str; 4] = [
    "TSNonNullExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "ChainExpression",
];

struct Chain<'v> {
    root: Node<'v>,
    members: Vec<Node<'v>>,
    keys: Vec<String>,
}

struct Source<'v> {
    node: Node<'v>,
    keys: Vec<String>,
}

pub(super) fn unwrapped(node: Node) -> Node {
    unwrap(node, &TRANSPARENT)
}
/// `String(literal.value)`.
fn literal_text(literal: Node) -> String {
    match literal.get("value") {
        Value::Number(number) => js_number(number),
        Value::Bool(flag) => flag.to_string(),
        Value::Text(..) => literal.text("value").map(|text| text.into_owned()).unwrap_or_default(),
        _ if literal.has("bigint") => literal.text("bigint").map(|text| text.into_owned()).unwrap_or_default(),
        _ if literal.has("regex") && !literal.is_null_value() => {
            literal.text("raw").map(|raw| raw.into_owned()).unwrap_or_default()
        }
        _ => "null".to_string(),
    }
}

/// `memberKeyOf(member, '*')`.
fn member_key(member: Node) -> String {
    let Some(property) = member.node("property") else {
        return ANY_KEY.to_string();
    };
    if !member.flag("computed") && property.is("Identifier") {
        return property.name().map(|name| name.into_owned()).unwrap_or_default();
    }
    if property.is("Literal") {
        literal_text(property)
    } else {
        ANY_KEY.to_string()
    }
}

fn member_chain(expression: Node) -> Option<Chain> {
    let mut nodes = vec![unwrapped(expression)];
    while let Some(next) = nodes
        .last()
        .filter(|node| node.is("MemberExpression"))
        .and_then(|node| node.node("object"))
    {
        nodes.push(unwrapped(next));
    }
    let root = nodes.pop().filter(|root| root.is("Identifier"))?;
    let keys = nodes.iter().rev().map(|member| member_key(*member)).collect();
    Some(Chain {
        root,
        members: nodes,
        keys,
    })
}

/// The place a chain names, its root name first: `process.env.MODE` is `["process", "env", "MODE"]`.
pub(super) fn chain_path(expression: Node) -> Option<Vec<String>> {
    let chain = member_chain(expression)?;
    Some([vec![chain.root.name().unwrap_or_default().into_owned()], chain.keys].concat())
}

fn overlaps(read: &[String], written: &[String]) -> bool {
    read.iter()
        .zip(written)
        .all(|(read, written)| read == written || read == ANY_KEY || written == ANY_KEY)
}

fn property_name(key: Node) -> String {
    match key.name() {
        Some(name) => name.into_owned(),
        None if key.is("Literal") => literal_text(key),
        None => "undefined".to_string(),
    }
}

/// `patternKeys`: the keys a declared name takes from the value its declaration destructures.
fn pattern_keys(identifier: Node) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut child = identifier;
    for parent in identifier.ancestors() {
        if parent.is("VariableDeclarator") {
            break;
        }
        match parent.kind() {
            "RestElement" => keys.clear(),
            "Property" if parent.node("value") == Some(child) => {
                let key = if parent.flag("computed") {
                    ANY_KEY.to_string()
                } else {
                    parent.node("key").map(property_name).unwrap_or_default()
                };
                keys.push(key);
            }
            "ArrayPattern" => keys.push(ANY_KEY.to_string()),
            "AssignmentPattern" | "ObjectPattern" => {}
            _ => return Vec::new(),
        }
        child = parent;
    }
    keys.reverse();
    keys
}

/// `childrenOf`: every node field of a node but its types, only the value of a plain property and the object of a
/// plain member.
fn children_of(node: Node) -> Vec<Node> {
    if node.is("Property") && !node.flag("computed") {
        return node.node("value").into_iter().collect();
    }
    if node.is("MemberExpression") && !node.flag("computed") {
        return node.node("object").into_iter().collect();
    }
    let mut found = Vec::new();
    for (key, value) in node.fields() {
        if SKIPPED_KEYS.contains(&key) {
            continue;
        }
        match value {
            Value::Node(index) => found.push(node.view.at(index)),
            Value::List(..) => found.extend(node.view.items(value).iter().filter_map(|item| match item {
                Value::Node(index) => Some(node.view.at(*index)),
                _ => None,
            })),
            _ => {}
        }
    }
    found.retain(|child| !child.kind().is_empty());
    found
}

struct Reads<'r, 'a, 's> {
    references: &'r References<'a, 's>,
    function_scope: Option<Node<'s>>,
    seen: HashMap<SymbolId, HashSet<Vec<String>>>,
}

impl<'s> Reads<'_, '_, 's> {
    /// `isFunctionLocal`.
    fn is_function_local(&self, symbol: SymbolId) -> bool {
        self.references.variable_scope(symbol) == self.function_scope
            && self
                .references
                .scopes
                .defs(symbol)
                .iter()
                .all(|definition| definition.kind == DefKind::Variable)
    }

    /// `sourcesOf`: every write of the variable, its value and the keys that lead from it to the place read.
    fn sources(&self, symbol: SymbolId, keys: &[String]) -> Vec<Source<'s>> {
        let scopes = self.references.scopes;
        let mut writes: Vec<(Node<'s>, Node<'s>)> = Vec::new();
        for definition in scopes.defs(symbol) {
            writes.extend(
                binding_writes(definition.name)
                    .into_iter()
                    .map(|written| (definition.name, written)),
            );
        }
        for reference in scopes
            .references(symbol)
            .into_iter()
            .filter(|reference| reference.write && scopes.referenced(reference.identifier) == Some(symbol))
        {
            writes.extend(
                reference_writes(reference.identifier)
                    .into_iter()
                    .map(|written| (reference.identifier, written)),
            );
        }
        writes
            .into_iter()
            .map(|(identifier, written)| match member_chain(written) {
                None => Source {
                    node: written,
                    keys: Vec::new(),
                },
                Some(chain) => Source {
                    node: chain.root,
                    keys: [chain.keys, pattern_keys(identifier), keys.to_vec()].concat(),
                },
            })
            .collect()
    }

    fn chain_reads(&mut self, chain: &Chain<'s>, keys: &[String]) -> (Vec<String>, Vec<Source<'s>>) {
        let suffix: Vec<String> = [chain.keys.clone(), keys.to_vec()].concat();
        let path = if suffix.len() > MAX_KEYS {
            vec![ANY_KEY.to_string()]
        } else {
            [vec![chain.root.name().unwrap_or_default().into_owned()], suffix.clone()].concat()
        };
        let mut next: Vec<Source> = chain
            .members
            .iter()
            .filter(|member| member.flag("computed"))
            .filter_map(|member| member.node("property"))
            .map(|node| Source { node, keys: Vec::new() })
            .collect();
        let name = chain.root.name().unwrap_or_default();
        if let Some(symbol) = self.references.scopes.find_by_name(&name, chain.root)
            && self.is_function_local(symbol)
            && suffix.len() <= MAX_KEYS
            && self.seen.entry(symbol).or_default().insert(suffix.clone())
        {
            next.extend(self.sources(symbol, &suffix));
        }
        (path, next)
    }
}

/// `readsWrittenLocation`: whether the right side of `assignment` reads a place that overlaps the one it writes.
pub fn reads_written_location(assignment: Node, references: &References) -> bool {
    let Some(written) = assignment.node("left").and_then(member_chain) else {
        return true;
    };
    let target: Vec<String> = [vec![written.root.name().unwrap_or_default().into_owned()], written.keys].concat();
    let mut reads = Reads {
        references,
        function_scope: variable_scope_of(assignment),
        seen: HashMap::new(),
    };
    let mut pending: Vec<Source> = assignment
        .node("right")
        .into_iter()
        .map(|node| Source { node, keys: Vec::new() })
        .collect();
    let mut at = 0;
    while at < pending.len() {
        let Source { node, keys } = std::mem::replace(
            &mut pending[at],
            Source {
                node: assignment,
                keys: Vec::new(),
            },
        );
        at += 1;
        let chain = if node.is("Identifier") || node.is("MemberExpression") {
            member_chain(node)
        } else {
            None
        };
        match chain {
            None => pending.extend(children_of(node).into_iter().map(|child| Source {
                node: child,
                keys: Vec::new(),
            })),
            Some(chain) => {
                let (path, next) = reads.chain_reads(&chain, &keys);
                if overlaps(&path, &target) {
                    return true;
                }
                pending.extend(next);
            }
        }
    }
    false
}
