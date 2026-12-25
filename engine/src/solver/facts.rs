//! `solveFacts` of `shared/logic/sync/solve-facts.mts`: the truth table first, the solver only when values matter.
use super::formula::bounds_of;
use super::table::{decide_by_truth_table, literal_choice};
use super::{Options, Verdict, decide};
use crate::typescript::rules::logic_terms::{Term, any_node, key};
use std::collections::HashSet;

fn is_relation(node: &Term) -> bool {
    node.is_comparison() || (node.kind == "binary" && matches!(node.value(), Some("===" | "!==")))
}

fn relation_operands(root: &Term, found: &mut Vec<String>) {
    for child in &root.children {
        relation_operands(child, found);
    }
    if literal_choice(root).is_none() && is_relation(root) {
        found.extend(root.children.iter().filter(|child| child.kind != "literal").map(key));
    }
}

fn choice_values(root: &Term, found: &mut Vec<String>) {
    for child in &root.children {
        choice_values(child, found);
    }
    if let Some(choice) = literal_choice(root) {
        found.push(key(choice.value));
    }
}

fn collected(terms: &[&Term], collect: fn(&Term, &mut Vec<String>)) -> Vec<String> {
    let mut found = Vec::new();
    for term in terms {
        collect(term, &mut found);
    }
    found
}

/// Whether the query compares something the conditions compare too, or anything is both chosen and compared.
pub fn needs_values(conditions: &[Term], query: &Term) -> bool {
    let asked = collected(&[query], relation_operands);
    let before: Vec<&Term> = conditions.iter().collect();
    let known: HashSet<String> = collected(&before, relation_operands).into_iter().collect();
    let linked = asked.iter().enumerate().any(|(index, operand)| {
        known.contains(operand) || asked.iter().position(|other| other == operand) != Some(index)
    });
    let every: Vec<&Term> = conditions.iter().chain([query]).collect();
    let compared: HashSet<String> = collected(&every, relation_operands).into_iter().collect();
    linked
        || collected(&every, choice_values)
            .iter()
            .any(|value| compared.contains(value))
}

fn has_exact_arithmetic(node: &Term) -> bool {
    let operator = matches!(node.kind, "binary" | "unary") && matches!(node.value(), Some("+" | "-" | "*"));
    node.bits.is_none() && operator && node.children.iter().any(|child| child.integer)
}

/// `hasVectorOperations`: a fixed-width operation, whose wrap-around the truth table cannot see.
fn has_vector_operation(node: &Term) -> bool {
    node.bits.is_some() && matches!(node.kind, "binary" | "unary" | "cast" | "abs")
}

/// What the conditions say about the query: "true", "false", "open" or "unreachable".
pub fn solve_facts(conditions: &[Term], query: &Term) -> Verdict {
    let quick = decide_by_truth_table(conditions, query);
    if let Some(settled) = quick.filter(|verdict| *verdict != Verdict::Open) {
        return settled;
    }
    let numbers = |node: &Term| bounds_of(node).is_some() || has_exact_arithmetic(node) || has_vector_operation(node);
    let asks = quick.is_none()
        || needs_values(conditions, query)
        || conditions.iter().chain([query]).any(|term| any_node(term, &numbers));
    if asks {
        decide(conditions, query, Options::default())
    } else {
        Verdict::Open
    }
}
