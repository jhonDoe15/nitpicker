//! `simplerForms` of `shared/logic/simplify/simpler-forms.mts`: normalize a term with the simpler rewrites, factor
//! negations out of `&&`/`||` chains, repeat, and list the parts that changed with their printed simpler form.
use super::factoring::factor_negations;
use super::statements::{STATEMENT_REWRITES, rewrite_block, same_range};
use crate::typescript::rules::logic_terms::print::print;
use crate::typescript::rules::logic_terms::rewrites::{
    boolean_ternary, double_negation, flipped, negated_boolean_literal, negated_ternary,
};
use crate::typescript::rules::logic_terms::{Term, is_boolean_valued, is_statement, key};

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

fn child_context(node: &Term, index: usize, boolean_context: bool) -> bool {
    match node.kind {
        "if" => index == 0,
        "unary" => node.value() == Some("!"),
        "logical" => node.value() != Some("??") && boolean_context,
        "conditional" => index == 0 || boolean_context,
        _ => false,
    }
}

fn rewrite_once(node: Term, boolean_context: bool, applied: &mut Vec<Applied>) -> Term {
    if node.kind == "block" {
        let found = STATEMENT_REWRITES
            .iter()
            .find_map(|name| rewrite_block(name, &node).map(|found| (*name, found)));
        let Some((rewrite, (result, range))) = found else {
            return node;
        };
        applied.push(Applied { rewrite, range });
        return result;
    }
    if is_statement(&node) {
        return node;
    }
    let Some((rewrite, result)) = expression_rewrite(&node, boolean_context) else {
        return node;
    };
    applied.push(Applied {
        rewrite,
        range: node.range,
    });
    result
}

fn rewrite_pass(node: &Term, boolean_context: bool, applied: &mut Vec<Applied>) -> Term {
    let children = node
        .children
        .iter()
        .enumerate()
        .map(|(index, child)| rewrite_pass(child, child_context(node, index, boolean_context), applied))
        .collect();
    rewrite_once(with_children(node, children), boolean_context, applied)
}

/// `withChildren`: the node with other children, the rest of it kept.
pub fn with_children(node: &Term, children: Vec<Term>) -> Term {
    Term {
        children,
        value: node.value.clone(),
        ..*node
    }
}

/// `normalize` with the simpler rewrites, for an expression or a block.
fn normalize(root: &Term, boolean_context: bool, applied: &mut Vec<Applied>) -> Term {
    let mut current = root.clone();
    for _ in 0..MAX_PASSES {
        let before = applied.len();
        current = rewrite_pass(&current, boolean_context, applied);
        if applied.len() == before {
            break;
        }
    }
    current
}

fn simplify(root: &Term, boolean_context: bool) -> (Term, Vec<Applied>) {
    let mut applied = Vec::new();
    let mut current = root.clone();
    for _ in 0..MAX_ROUNDS {
        let normal = normalize(&current, boolean_context, &mut applied);
        let before = applied.len();
        current = factor_negations(&normal, &mut applied);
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
        if key(left) == key(right) {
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

pub fn simpler_forms(root: &Term, boolean_context: bool) -> Vec<Found> {
    let (simpler, applied) = simplify(root, boolean_context);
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
