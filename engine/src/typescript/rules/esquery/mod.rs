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
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;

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
            complex: complex.then_some(parsed),
        })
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

/// What the walk does at one kind of node: the visitor keys it goes on by, and the selectors that can match it.
struct Plan {
    keys: &'static [&'static str],
    selectors: Vec<usize>,
}

/// The selectors of one visitor.
pub struct Selectors {
    list: Vec<Selector>,
    /// By the address of the kind's name: a view keeps each kind once per thread.
    plans: RefCell<FxHashMap<*const u8, Rc<Plan>>>,
}

impl Selectors {
    pub fn new(list: Vec<Selector>) -> Selectors {
        Selectors {
            list,
            plans: RefCell::default(),
        }
    }

    fn plan(&self, kind: &str) -> Rc<Plan> {
        let may_match = |selector: &Selector| selector.types.as_ref().is_none_or(|types| types.contains(&kind));
        let made = || {
            Rc::new(Plan {
                keys: keys::keys(kind).unwrap_or_default(),
                selectors: (0..self.list.len()).filter(|at| may_match(&self.list[*at])).collect(),
            })
        };
        Rc::clone(self.plans.borrow_mut().entry(kind.as_ptr()).or_insert_with(made))
    }

    /// Calls `found` with each node oxlint calls a visitor for and the place of its selector, in the order of oxlint's
    /// walk: parents before children, by the visitor keys.
    pub fn each_match<'v>(
        &self,
        program: Node<'v>,
        found: &mut dyn FnMut(Node<'v>, usize),
    ) -> Result<(), Unanswered> {
        let mut ancestors: Vec<Node> = Vec::new();
        let mut pending = vec![(program, 0)];
        let mut under = Vec::new();
        while let Some((node, depth)) = pending.pop() {
            ancestors.truncate(depth);
            let plan = self.plan(node.kind());
            for at in &plan.selectors {
                let complex = self.list[*at].complex.as_ref();
                if complex.map_or(Ok(true), |sel| matcher::matches(sel, node, &ancestors))? {
                    found(node, *at);
                }
            }
            ancestors.push(node);
            for key in plan.keys {
                values::push_nodes(node, key, &mut under);
            }
            pending.extend(under.drain(..).rev().map(|child| (child, depth + 1)));
        }
        Ok(())
    }
}

/// The nodes under `node` by oxlint's visitor keys, in key order.
fn children(node: Node) -> Vec<Node> {
    let mut found = Vec::new();
    for key in keys::keys(node.kind()).unwrap_or_default() {
        values::push_nodes(node, key, &mut found);
    }
    found
}
