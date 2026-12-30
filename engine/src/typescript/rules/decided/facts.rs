//! `facts.mts` and `solve-facts.mts`: a condition as a term, what it tells when it held or failed, which earlier
//! facts bear on a query, and the fact that decides it.
use super::built::{Built, any, has_models, model_reason, not, rebuilt, to_built};
use super::scan::{Scan, inside};
use crate::solver::Verdict;
use crate::solver::facts::solve_facts;
use crate::typescript::rules::logic_terms::{Term, ValueModel};
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::tables::type_flags;
use rustc_hash::{FxHashMap, FxHashSet as HashSet};
use std::rc::Rc;

pub struct Known {
    pub built: Built,
    pub term: Term,
    pub names: HashSet<String>,
    pub reads_members: bool,
    pub reason: Option<String>,
}

pub type Fact = Rc<Known>;

/// A condition as the rule reads it: its term, and what it names and reads as written.
pub struct Condition {
    pub built: Built,
    pub names: HashSet<String>,
    reads_members: bool,
}

const MAX_FACTS: usize = 24;
const REASON_TRIES: usize = 6;
const DEFAULT_REASON: &str = "the conditions before it decide it together";

fn names_of(root: &Built, names: &mut HashSet<String>) {
    if root.kind() == "name"
        && let Some(value) = root.value()
    {
        names.insert(value.to_string());
    }
    for child in &root.children {
        names_of(child, names);
    }
}

fn reads_members(root: &Built) -> bool {
    any(root, &|node| matches!(node.kind(), "member" | "index" | "call"))
}

/// `factOfTerm`: the fact that the already built `raw` term holds or fails.
pub fn fact_of_term(raw: Built, holds: bool, reason: Option<String>) -> Fact {
    let mut names = HashSet::default();
    names_of(&raw, &mut names);
    let reads = reads_members(&raw);
    let built = if holds { raw } else { not(raw) };
    Rc::new(Known {
        term: built.term(),
        built,
        names,
        reads_members: reads,
        reason,
    })
}

fn is_relation(node: Node) -> bool {
    node.is("BinaryExpression") && matches!(node.text("operator").as_deref(), Some("<" | "<=" | ">" | ">="))
}

/// `verdictOf` and `solveFacts` answers the rule acts on.
pub fn decided(verdict: Verdict) -> Option<bool> {
    match verdict {
        Verdict::True => Some(true),
        Verdict::False => Some(false),
        _ => None,
    }
}

fn solved(conditions: &[&Term], query: &Term) -> Verdict {
    let owned: Vec<Term> = conditions.iter().copied().cloned().collect();
    solve_facts(&owned, query)
}

/// `relevantFacts`: the facts that share a name with the query, through any chain of shared names; the last 24.
pub fn relevant_facts(facts: &[Fact], names: &HashSet<String>) -> Vec<Fact> {
    let mut reached = names.clone();
    let mut kept = vec![false; facts.len()];
    loop {
        let joined: Vec<usize> = (0..facts.len())
            .filter(|index| !kept[*index] && facts[*index].names.iter().any(|name| reached.contains(name)))
            .collect();
        for index in &joined {
            kept[*index] = true;
        }
        for index in &joined {
            reached.extend(facts[*index].names.iter().cloned());
        }
        if joined.is_empty() {
            break;
        }
    }
    let chosen: Vec<Fact> = facts
        .iter()
        .enumerate()
        .filter(|(index, _)| kept[*index])
        .map(|(_, known)| Rc::clone(known))
        .collect();
    let skip = chosen.len().saturating_sub(MAX_FACTS);
    chosen.into_iter().skip(skip).collect()
}

/// `verdictOf`: true or false when the facts decide the condition.
pub fn verdict_of(facts: &[Fact], query: &Built) -> Option<bool> {
    if facts.is_empty() && !has_models(query) {
        return None;
    }
    let terms: Vec<&Term> = facts.iter().map(|known| &known.term).collect();
    decided(solved(&terms, &query.term()))
}

/// `decidingFactWithin`: the reason a value model gives, or the latest of the last 6 facts that decides alone.
pub fn deciding_fact(facts: &[Fact], query: &Built, verdict: bool) -> (Option<String>, Option<Fact>) {
    let wanted = if verdict { Verdict::True } else { Verdict::False };
    let term = query.term();
    if let Some(reason) = model_reason(query)
        && solved(&[], &term) == wanted
    {
        return (Some(reason.to_string()), None);
    }
    let found = facts
        .iter()
        .rev()
        .take(REASON_TRIES)
        .find(|known| solved(&[&known.term], &term) == wanted);
    match found {
        Some(known) => (known.reason.clone(), Some(Rc::clone(known))),
        None => (None, None),
    }
}

pub fn reason_or_default(reason: Option<String>) -> String {
    reason.unwrap_or_else(|| DEFAULT_REASON.to_string())
}

impl<'s> Scan<'s, '_> {
    /// Order comparisons whose operands are not both numbers, by range.
    fn untyped_comparisons(&self, node: Node) -> HashSet<(u32, u32)> {
        let number = |side: Option<Node>| side.is_some_and(|side| self.is_typed(side, type_flags::NUMBER_LIKE));
        inside(node)
            .into_iter()
            .filter(|child| is_relation(*child) && !(number(child.node("left")) && number(child.node("right"))))
            .map(|child| (child.start(), child.end()))
            .collect()
    }

    /// `baseTerm`: order comparisons that are not over numbers become named atoms, then the value models and the
    /// reads of properties that may change go on the terms.
    pub fn base_term(&self, node: Node<'s>) -> Built {
        let untyped = self.untyped_comparisons(node);
        let mut built = to_built(node, self.file.text);
        if !untyped.is_empty() {
            built = rebuilt(&built, &mut |current, children| {
                let rebuilt = current.with_children(children);
                if !(current.is_comparison() && untyped.contains(&current.range.unwrap_or((0, 0)))) {
                    return rebuilt;
                }
                Built::new("name", Some(&format!("#compare {}", rebuilt.key())), Vec::new()).with_range(current.range)
            });
        }
        let models = self.model_tags(node);
        let modelled = if models.is_empty() {
            built
        } else {
            rebuilt(&built, &mut |current, children| {
                let mut rebuilt = current.with_children(children);
                if let Some(model) = current.range.and_then(|range| models.get(&range)) {
                    rebuilt.head.model = Some(*model);
                }
                rebuilt
            })
        };
        let unsteady: HashSet<(u32, u32)> = inside(node)
            .into_iter()
            .filter(|read| self.is_unsteady_read(*read))
            .map(|read| (read.start(), read.end()))
            .collect();
        if unsteady.is_empty() {
            return modelled;
        }
        rebuilt(&modelled, &mut |current, children| {
            let rebuilt = current.with_children(children);
            let is_unsteady = current.kind() == "member" && unsteady.contains(&current.range.unwrap_or((0, 0)));
            if is_unsteady {
                Built::new("call", None, vec![rebuilt]).with_range(current.range)
            } else {
                rebuilt
            }
        })
    }

    /// `conditionTerm`: the base term with calls of same-file predicates read as what they return, kept for the node.
    pub fn condition(&self, node: Node<'s>) -> Rc<Condition> {
        if let Some(known) = self.conditions.borrow().get(&node.index) {
            return Rc::clone(known);
        }
        let raw = self.with_predicate_calls(to_built(node, self.file.text), node, false);
        let mut names = HashSet::default();
        names_of(&raw, &mut names);
        let read = Rc::new(Condition {
            built: self.with_predicate_calls(self.base_term(node), node, true),
            names,
            reads_members: reads_members(&raw),
        });
        self.conditions.borrow_mut().insert(node.index, Rc::clone(&read));
        read
    }

    /// `fact`: what the condition tells when it held (`holds`) or failed.
    pub fn fact(&self, node: Node<'s>, holds: bool, reason: Option<String>) -> Fact {
        let condition = self.condition(node);
        let built = condition.built.clone();
        let built = if holds { built } else { not(built) };
        Rc::new(Known {
            term: built.term(),
            built,
            names: condition.names.clone(),
            reads_members: condition.reads_members,
            reason,
        })
    }

    pub fn model_tags(&self, root: Node<'s>) -> FxHashMap<(u32, u32), ValueModel> {
        inside(root)
            .into_iter()
            .filter_map(|node| self.model_of(node).map(|model| ((node.start(), node.end()), model)))
            .collect()
    }
}
