//! esquery selectors as oxlint 1.88.0 runs them for a JS plugin's visitor: a selector names the node types it can
//! match (`analyzeSelector`), and one with more than types to it is matched with esquery 1.7.0 (`matches`) against
//! the ancestors oxlint's walk keeps. The walk follows oxlint's visitor keys, so it reaches the nodes oxlint visits.
mod keys;
mod matcher;
mod parse;
#[cfg(test)]
mod tests;
mod values;

use crate::typescript::rules::support::view::Node;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Child,
    Descendant,
    Sibling,
    Adjacent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttrOp {
    Equal,
    NotEqual,
    Below,
    AtMost,
    Above,
    AtLeast,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AttrValue {
    Text(String),
    Number(f64),
    Type(String),
    Regex { pattern: String, flags: String },
}

/// A selector as esquery parses it; each side of a combinator keeps whether it was marked as the subject (`!`).
#[derive(Clone, Debug, PartialEq)]
pub enum Sel {
    Wildcard,
    Identifier(String),
    ExactNode,
    Field(String),
    Matches(Vec<Sel>),
    Compound(Vec<Sel>),
    Not(Vec<Sel>),
    Has(Vec<Sel>),
    Binary {
        op: Op,
        left: Box<(Sel, bool)>,
        right: Box<(Sel, bool)>,
    },
    Attribute {
        name: String,
        op: Option<AttrOp>,
        value: Option<AttrValue>,
    },
    Nth {
        index: i64,
        last: bool,
    },
    Class(String),
}

/// A visitor key of a JS plugin: the node types it is called for (`None` for all) and the selector it must match
/// besides, when it is more than node types.
pub struct Selector {
    types: Option<Vec<&'static str>>,
    complex: Option<Sel>,
}

/// What `matches` could not answer, such as a regular expression the engine's matcher does not cover.
#[derive(Debug)]
pub struct Unanswered;

impl Selector {
    /// The visitor key as oxlint reads it, or `None` when oxlint would refuse it.
    pub fn parse(key: &str) -> Option<Selector> {
        let name = key.strip_suffix(":exit").unwrap_or(key);
        if let Some(kind) = keys::SELECTABLE.iter().find(|kind| **kind == name) {
            return Some(Selector {
                types: Some(vec![kind]),
                complex: None,
            });
        }
        if name == "*" {
            return Some(Selector {
                types: None,
                complex: None,
            });
        }
        let parsed = parse::parse(name)??;
        let mut complex = false;
        let types = analyze(&parsed, &mut complex)?;
        Some(Selector {
            types,
            complex: Some(parsed).filter(|_| complex),
        })
    }

    /// Whether oxlint calls the visitor for this node, which `ancestors` (parent first) lead to.
    pub fn matches(&self, node: Node, ancestors: &[Node]) -> Result<bool, Unanswered> {
        if self.types.as_ref().is_some_and(|types| !types.contains(&node.kind())) {
            return Ok(false);
        }
        self.complex
            .as_ref()
            .map_or(Ok(true), |sel| matcher::matches(sel, node, ancestors))
    }
}

fn analyze(sel: &Sel, complex: &mut bool) -> Option<Option<Vec<&'static str>>> {
    Some(match sel {
        Sel::Identifier(name) => Some(keys::SELECTABLE.iter().filter(|kind| **kind == name).copied().collect()),
        Sel::Not(list) => {
            for inner in list {
                analyze(inner, complex)?;
            }
            *complex = true;
            None
        }
        Sel::Matches(list) => {
            let mut found = Some(Vec::new());
            for inner in list {
                match (analyze(inner, complex)?, found.as_mut()) {
                    (None, _) => found = None,
                    (Some(kinds), Some(all)) => {
                        for kind in kinds {
                            if !all.contains(&kind) {
                                all.push(kind);
                            }
                        }
                    }
                    (Some(_), None) => {}
                }
            }
            found
        }
        Sel::Compound(list) => {
            let mut found: Option<Vec<&'static str>> = None;
            for inner in list {
                if let Some(kinds) = analyze(inner, complex)? {
                    found = Some(match found {
                        None => kinds,
                        Some(all) => kinds.into_iter().filter(|kind| all.contains(kind)).collect(),
                    });
                }
            }
            found
        }
        Sel::Attribute { .. } | Sel::Field(_) | Sel::Nth { .. } => {
            *complex = true;
            None
        }
        Sel::Binary { left, right, .. } => {
            *complex = true;
            analyze(&left.0, complex)?;
            analyze(&right.0, complex)?
        }
        Sel::Class(name) => class_kinds(&name.to_lowercase(), complex)?,
        Sel::Wildcard => None,
        Sel::ExactNode | Sel::Has(_) => {
            *complex = true;
            None
        }
    })
}

fn class_kinds(name: &str, complex: &mut bool) -> Option<Option<Vec<&'static str>>> {
    let kinds = match name {
        "statement" => keys::STATEMENTS,
        "declaration" => keys::DECLARATIONS,
        "pattern" => {
            *complex = true;
            keys::PATTERNS
        }
        "expression" => {
            *complex = true;
            keys::EXPRESSIONS
        }
        "function" => keys::FUNCTIONS,
        _ => return None,
    };
    Some(Some(kinds.to_vec()))
}

/// Every node oxlint's walk visits, parents before children, with its ancestors, parent first.
pub fn walk<'v>(program: Node<'v>, visit: &mut dyn FnMut(Node<'v>, &[Node<'v>])) {
    let mut ancestors = Vec::new();
    walk_node(program, &mut ancestors, visit);
}

fn walk_node<'v>(node: Node<'v>, ancestors: &mut Vec<Node<'v>>, visit: &mut dyn FnMut(Node<'v>, &[Node<'v>])) {
    let parents: Vec<Node> = ancestors.iter().rev().copied().collect();
    visit(node, &parents);
    ancestors.push(node);
    for child in children(node) {
        walk_node(child, ancestors, visit);
    }
    ancestors.pop();
}

/// The nodes under `node` by oxlint's visitor keys, in key order.
fn children(node: Node) -> Vec<Node> {
    let Some(names) = keys::keys(node.kind()) else {
        return Vec::new();
    };
    names.iter().flat_map(|name| values::nodes_at(node, name)).collect()
}
