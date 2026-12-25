//! `factorNegations` of `shared/logic/simplify/negation-factoring.mts`: an `&&`/`||` chain whose operands are all
//! negated becomes one negation of the flipped chain, `!a && !b` as `!(a || b)`.
use super::simplify::{Applied, with_children};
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

fn factor(node: &Term, parent_operator: Option<&str>, applied: &mut Vec<Applied>) -> Term {
    let own = if node.kind == "logical" { node.value() } else { None };
    let children = node.children.iter().map(|child| factor(child, own, applied)).collect();
    let rebuilt = with_children(node, children);
    let is_chain_root =
        flipped(rebuilt.value()).is_some() && rebuilt.kind == "logical" && parent_operator != rebuilt.value();
    match if is_chain_root { factored(&rebuilt) } else { None } {
        Some(negated) => {
            applied.push(Applied {
                rewrite: "negation-factoring",
                range: node.range,
            });
            negated
        }
        None => rebuilt,
    }
}

pub fn factor_negations(root: &Term, applied: &mut Vec<Applied>) -> Term {
    factor(root, None, applied)
}
