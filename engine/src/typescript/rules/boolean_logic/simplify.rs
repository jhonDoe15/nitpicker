//! Normalize a term with the simpler rewrites, factor negations out of `&&`/`||` chains, repeat, and list the parts
//! that changed with their printed simpler form.
use super::factoring::factor_negations;
use super::statements::{STATEMENT_REWRITES, rewrite_block, same_range};
use crate::typescript::rules::logic_terms::normalize::child_context;
use crate::typescript::rules::logic_terms::print::print;
use crate::typescript::rules::logic_terms::rewrites::{
    boolean_ternary, double_negation, flipped, negated_boolean_literal, negated_ternary,
};
use crate::typescript::rules::logic_terms::{Term, is_boolean_valued, is_statement, same_key};

type Range = Option<(u32, u32)>;

const MAX_PASSES: usize = 100;
const MAX_ROUNDS: usize = 20;

/// A rewrite that applied, and the range it rewrote.
pub struct Applied {
    pub rewrite: &'static str,
    pub range: Range,
}

pub struct Found {
    pub range: (u32, u32),
    pub term: Term,
    pub form: String,
    pub swapped: bool,
}

fn double_negations(node: &Term) -> usize {
    let own = usize::from(node.is_not() && node.children.first().is_some_and(Term::is_not));
    own + node.children.iter().map(double_negations).sum::<usize>()
}

pub fn adds_double_negation(before: &[&Term], after: &[&Term]) -> bool {
    let count = |nodes: &[&Term]| nodes.iter().map(|node| double_negations(node)).sum::<usize>();
    count(after) > count(before)
}

fn expression_rewrite(node: &Term, boolean_context: bool) -> Option<(&'static str, Term)> {
    if let Some(result) = double_negation(node, boolean_context).filter(|_| !boolean_context) {
        return Some(("double-negation", result));
    }
    if let Some(result) = flipped(node) {
        return Some(("flipped-equality", result));
    }
    if let Some(result) = negated_boolean_literal(node) {
        return Some(("negated-boolean-literal", result));
    }
    let branches = node.children.get(1..).unwrap_or_default();
    let ternary = boolean_ternary(node, boolean_context)
        .filter(|result| branches.iter().all(is_boolean_valued) && !adds_double_negation(&[node], &[result]));
    if let Some(result) = ternary {
        return Some(("boolean-literal-ternary", result));
    }
    let negated = negated_ternary(node).filter(|_| branches.iter().all(|branch| branch.kind != "conditional"));
    negated.map(|result| ("negated-condition", result))
}

fn rewrite_once(node: &mut Term, boolean_context: bool, applied: &mut Vec<Applied>) {
    let found = if node.kind == "block" {
        STATEMENT_REWRITES
            .iter()
            .find_map(|name| rewrite_block(name, node).map(|(result, range)| (*name, result, range)))
    } else if is_statement(node) {
        None
    } else {
        expression_rewrite(node, boolean_context).map(|(name, result)| (name, result, node.range))
    };
    if let Some((rewrite, result, range)) = found {
        applied.push(Applied { rewrite, range });
        *node = result;
    }
}

fn rewrite_pass(node: &mut Term, boolean_context: bool, applied: &mut Vec<Applied>) {
    for index in 0..node.children.len() {
        let context = child_context(node, index, boolean_context);
        rewrite_pass(&mut node.children[index], context, applied);
    }
    rewrite_once(node, boolean_context, applied);
}

/// `withChildren`: the node with other children, the rest of it kept.
pub fn with_children(node: &Term, children: Vec<Term>) -> Term {
    Term {
        children,
        value: node.value.clone(),
        helper: node.helper.clone(),
        ..*node
    }
}

/// `normalize` with the simpler rewrites, for an expression or a block.
fn normalize(current: &mut Term, boolean_context: bool, applied: &mut Vec<Applied>) {
    for _ in 0..MAX_PASSES {
        let before = applied.len();
        rewrite_pass(current, boolean_context, applied);
        if applied.len() == before {
            break;
        }
    }
}

fn simplify(root: &Term, boolean_context: bool) -> (Term, Vec<Applied>) {
    let mut applied = Vec::new();
    let mut current = root.clone();
    for _ in 0..MAX_ROUNDS {
        normalize(&mut current, boolean_context, &mut applied);
        let before = applied.len();
        factor_negations(&mut current, &mut applied);
        if applied.len() == before {
            break;
        }
    }
    (current, applied)
}

fn same_places(before: &Term, after: &Term) -> bool {
    before.kind == after.kind
        && before.value == after.value
        && before.children.len() == after.children.len()
        && before
            .children
            .iter()
            .zip(&after.children)
            .all(|(left, right)| same_range(left.range, right.range))
}

/// `differences`: the smallest parts of `after` that changed, in the order a breadth-first walk meets them.
fn differences<'t>(before: &'t Term, after: &'t Term) -> Vec<&'t Term> {
    let mut found = Vec::new();
    let mut pending = vec![(before, after)];
    let mut next = 0;
    while let Some(&(left, right)) = pending.get(next) {
        next += 1;
        if same_key(left, right) {
            continue;
        }
        if left.kind == "block" && right.kind == "block" {
            for child in &right.children {
                match left
                    .children
                    .iter()
                    .find(|original| same_range(original.range, child.range))
                {
                    Some(original) => pending.push((original, child)),
                    None => found.push(child),
                }
            }
        } else if same_places(left, right) {
            pending.extend(left.children.iter().zip(&right.children));
        } else {
            found.push(right);
        }
    }
    found
}

fn compact(node: &Term) -> Term {
    if node.kind != "if" {
        return node.clone();
    }
    let elided = Term::new("block", None, vec![Term::new("statement", Some("…"), Vec::new())]);
    let children = node
        .children
        .iter()
        .map(|child| {
            if child.kind == "block" {
                elided.clone()
            } else {
                child.clone()
            }
        })
        .collect();
    with_children(node, children)
}

/// Whether any rewrite applies to the term, a yes for a term that may only seem to hold booleans.
pub fn may_be_simpler(assumed: Term, boolean_context: bool) -> bool {
    let (mut term, mut applied) = (assumed, Vec::new());
    rewrite_pass(&mut term, boolean_context, &mut applied);
    if applied.is_empty() {
        factor_negations(&mut term, &mut applied);
    }
    !applied.is_empty()
}

pub fn simpler_forms(root: &Term, boolean_context: bool) -> Vec<Found> {
    let (simpler, applied) = simplify(root, boolean_context);
    if applied.is_empty() {
        return Vec::new();
    }
    differences(root, &simpler)
        .into_iter()
        .filter_map(|node| {
            let range = node.range?;
            let negations = applied
                .iter()
                .filter(|applied| applied.rewrite == "negated-condition" && same_range(applied.range, node.range))
                .count();
            Some(Found {
                range,
                term: node.clone(),
                form: print(&compact(node)),
                swapped: negations % 2 == 1,
            })
        })
        .collect()
}
