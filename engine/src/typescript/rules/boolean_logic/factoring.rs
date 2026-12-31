//! An `&&`/`||` chain whose operands are all negated becomes one negation of the flipped chain, `!a && !b` as `!(a ||
//! b)`.
use super::simplify::Applied;
use crate::typescript::rules::logic_terms::{Term, logical, not};

fn flipped(operator: Option<&str>) -> Option<&'static str> {
    match operator {
        Some("&&") => Some("||"),
        Some("||") => Some("&&"),
        _ => None,
    }
}

fn chain_operands<'t>(node: &'t Term, operator: Option<&str>, found: &mut Vec<&'t Term>) {
    if node.kind == "logical" && node.value() == operator {
        node.children
            .iter()
            .for_each(|child| chain_operands(child, operator, found));
    } else {
        found.push(node);
    }
}

fn factored(node: &Term) -> Option<Term> {
    let mut operands = Vec::new();
    chain_operands(node, node.value(), &mut operands);
    if !operands.iter().all(|operand| operand.is_not()) {
        return None;
    }
    let operator = flipped(node.value());
    let mut inner = operands
        .into_iter()
        .filter_map(|operand| operand.children.first().cloned());
    let first = inner.next()?;
    let chained = inner.fold(first, |left, right| {
        logical(operator, vec![left, right]).placed(node.range)
    });
    Some(not(chained.placed(node.range)).placed(node.range))
}

fn factor(node: &mut Term, parent_operator: Option<&str>, applied: &mut Vec<Applied>) {
    let own = node.value.clone().filter(|_| node.kind == "logical");
    for child in &mut node.children {
        factor(child, own.as_deref(), applied);
    }
    let is_chain_root = flipped(own.as_deref()).is_some() && parent_operator != own.as_deref();
    let negated = if is_chain_root { factored(node) } else { None };
    if let Some(negated) = negated {
        applied.push(Applied {
            rewrite: "negation-factoring",
            range: node.range,
        });
        *node = negated;
    }
}

pub fn factor_negations(root: &mut Term, applied: &mut Vec<Applied>) {
    factor(root, None, applied);
}
