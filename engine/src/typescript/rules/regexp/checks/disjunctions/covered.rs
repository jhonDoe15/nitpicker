//! `isCoveredNode` of the plugin: whether every word one node accepts is accepted by another, read from normalized
//! nodes (characters as sets, quantifiers as their required copies and an optional rest), normalized lazily as the
//! plugin normalizes them.
use super::super::super::analysis::cache::Analysis;
use super::super::super::ast::Id;
use super::super::super::automata::Fail;
use super::equal::equal_nodes;
use super::normal::Norm;
use std::collections::HashMap;
use std::rc::Rc;

/// Beyond these the plugin would still go on, slower than a lint run should take or past what it can hold.
const MAX_STEPS: usize = 2_000_000;
const MAX_DEPTH: usize = 2_000;

pub struct Covered<'a, 'r> {
    pub(super) analysis: &'a Analysis<'r>,
    pub(super) normal: HashMap<Id, Rc<Norm>>,
    pub(super) alternatives: HashMap<Id, Rc<Vec<Rc<Norm>>>>,
    steps: usize,
    depth: usize,
    pub omit_right: bool,
}

impl<'a, 'r> Covered<'a, 'r> {
    pub fn new(analysis: &'a Analysis<'r>) -> Self {
        Covered {
            analysis,
            normal: HashMap::new(),
            alternatives: HashMap::new(),
            steps: 0,
            depth: 0,
            omit_right: false,
        }
    }

    /// `isCoveredNode(left, right, { canOmitRight })`.
    pub fn covers(&mut self, left: Id, right: Id, omit_right: bool) -> Result<bool, Fail> {
        self.omit_right = omit_right;
        let (left, right) = (self.normalize(left)?, self.normalize(right)?);
        self.covered(&left, &right)
    }

    fn covered(&mut self, left: &Rc<Norm>, right: &Rc<Norm>) -> Result<bool, Fail> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err(Fail::Refused);
        }
        if let Some(alternatives) = self.disjunction(right)? {
            for alternative in alternatives.iter() {
                if !self.covered(left, alternative)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        if let Some(alternatives) = self.disjunction(left)? {
            return self.any(&alternatives, right);
        }
        match (&**left, &**right) {
            (Norm::Alt(one), Norm::Alt(other)) => self.alt_nodes(one, other),
            (Norm::Alt(one), _) => self.alt_nodes(one, std::slice::from_ref(right)),
            (_, Norm::Alt(other)) => self.alt_nodes(std::slice::from_ref(left), other),
            (Norm::Optional(..), _) | (_, Norm::Optional(..)) => {
                self.alt_nodes(std::slice::from_ref(left), std::slice::from_ref(right))
            }
            (Norm::Other(one), Norm::Other(other)) => Ok(equal_nodes(self.analysis, *one, *other)),
            (Norm::Other(_), _) | (_, Norm::Other(_)) => Ok(false),
            (Norm::Look(one), Norm::Look(other)) => {
                let pattern = self.analysis.pattern;
                let (a, b) = (pattern.node(*one), pattern.node(*other));
                if a.kind == b.kind && !a.negate && !b.negate {
                    let (lefts, rights) = (self.alternatives_of(*one)?, self.alternatives_of(*other)?);
                    for right in rights.iter() {
                        if !self.any(&lefts, right)? {
                            return Ok(false);
                        }
                    }
                    return Ok(true);
                }
                Ok(equal_nodes(self.analysis, *one, *other))
            }
            (Norm::Look(_), _) | (_, Norm::Look(_)) => Ok(false),
            (Norm::Char(one), Norm::Char(other)) => Ok(other.is_subset_of(one)),
            _ => Ok(false),
        }
    }

    /// `isCoveredAnyNode`.
    fn any(&mut self, left: &[Rc<Norm>], right: &Rc<Norm>) -> Result<bool, Fail> {
        for one in left {
            if self.covered(one, right)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn omit_ends(&self, nodes: &[Rc<Norm>]) -> Vec<Rc<Norm>> {
        if !self.omit_right {
            return nodes.to_vec();
        }
        let keep = nodes
            .iter()
            .rposition(|node| !matches!(**node, Norm::Optional(..)))
            .map_or(0, |at| at + 1);
        nodes[..keep].to_vec()
    }

    /// `isCoveredAltNodes`, with the recursion bounded.
    fn alt_nodes(&mut self, left: &[Rc<Norm>], right: &[Rc<Norm>]) -> Result<bool, Fail> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Fail::Refused);
        }
        let result = self.alt_nodes_unbounded(left, right);
        self.depth -= 1;
        result
    }

    fn alt_nodes_unbounded(&mut self, left: &[Rc<Norm>], right: &[Rc<Norm>]) -> Result<bool, Fail> {
        let (left_nodes, right_nodes) = (self.omit_ends(left), self.omit_ends(right));
        let (mut left, mut right) = (left_nodes.as_slice(), right_nodes.as_slice());
        let with = |first: Rc<Norm>, rest: &[Rc<Norm>]| -> Vec<Rc<Norm>> {
            std::iter::once(first).chain(rest.iter().cloned()).collect()
        };
        // Both lists are walked from the front by narrowing slices: removing the first element shifts the rest.
        while let (Some((le, left_rest)), Some((re, right_rest))) = (left.split_first(), right.split_first()) {
            let (le, re) = (le.clone(), re.clone());
            (left, right) = (left_rest, right_rest);
            if let Norm::Optional(right_id, right_max) = *re {
                let right_element = self.element(right_id)?;
                if let Norm::Optional(left_id, left_max) = *le {
                    let left_element = self.element(left_id)?;
                    if !self.covered(&left_element, &right_element)? {
                        return Ok(false);
                    }
                    if let Some(less) = decrement(left_id, left_max, right_max) {
                        return self.alt_nodes(&with(less, &left), &right);
                    }
                    if let Some(less) = decrement(right_id, right_max, left_max) {
                        return self.alt_nodes(&left, &with(less, &right));
                    }
                } else {
                    if !self.covered(&le, &right_element)? {
                        return Ok(false);
                    }
                    if !self.alt_nodes(&with(le.clone(), &left), &right)? {
                        return Ok(false);
                    }
                    if let Some(less) = decrement(right_id, right_max, 1.0) {
                        return self.alt_nodes(&left, &with(less, &right));
                    }
                }
            } else if let Norm::Optional(left_id, left_max) = *le {
                if self.alt_nodes(&left, &with(re.clone(), &right))? {
                    return Ok(true);
                }
                let left_element = self.element(left_id)?;
                if !self.covered(&left_element, &re)? {
                    return Ok(false);
                }
                if let Some(less) = decrement(left_id, left_max, 1.0)
                    && self.alt_nodes(&with(less, &left), &right)?
                {
                    return Ok(true);
                }
            } else if !self.covered(&le, &re)? {
                return Ok(false);
            }
        }
        if !self.omit_right && !right.is_empty() {
            return Ok(false);
        }
        Ok(left.is_empty())
    }
}

/// `decrementMax`.
fn decrement(id: Id, max: f64, by: f64) -> Option<Rc<Norm>> {
    if max <= by {
        return None;
    }
    Some(Rc::new(Norm::Optional(
        id,
        if max == f64::INFINITY { max } else { max - by },
    )))
}
