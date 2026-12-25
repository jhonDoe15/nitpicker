//! The language comparisons of no-dupe-disjunctions: `toNFA` of an element (assertions simplified away where refa
//! can, the NFA partial where it cannot), and `isSubsetOf` and `getSubsetRelation`, which compare minimal DFAs made
//! with at most 100,000 nodes.
use super::Fail;
use super::dfa::{self, Dfa};
use super::nfa::{self, Factory, Graph, Nfa, Unsupported, intersect};
use super::parser::{Assertions, Backreferences, Options, Parser};
use super::transform;
use super::tree::{Concat, Element};
use crate::typescript::rules::regexp::ast::Id;

const MAX_DFA_NODES: usize = 100_000;

/// Past this depth of `structurallyEqual`'s walk the plugin may run out of stack: the file goes back to ESLint.
const MAX_EQUAL_DEPTH: usize = 2_000;

fn equal(one: &Dfa, other: &Dfa) -> Result<bool, Fail> {
    dfa::structurally_equal_within(one, other, MAX_EQUAL_DEPTH).ok_or(Fail::Refused)
}

/// An element's NFA, `partial` when assertions or backreferences were left out of it.
pub struct Made {
    pub nfa: Nfa,
    pub partial: bool,
}

fn contains(alternatives: &[Concat], unknowns: bool) -> bool {
    alternatives
        .iter()
        .flat_map(|concat| &concat.elements)
        .any(|element| match element {
            Element::Assertion { .. } => true,
            Element::Unknown { .. } => unknowns,
            Element::Alternation { alternatives, .. } | Element::Quantifier { alternatives, .. } => {
                contains(alternatives, unknowns)
            }
            Element::Class { .. } => false,
        })
}

/// `toNFA`: where refa throws, the empty NFA, partial.
pub fn to_nfa(graph: &mut Graph, parser: &mut Parser, id: Id) -> Result<Made, Fail> {
    let attempt = (|| {
        let mut expression = parser.parse(id, Options::new(Backreferences::Unknown, Assertions::Parse))?;
        if contains(&expression.alternatives, false) {
            transform::simplify(&mut expression)?;
        }
        let mut factory = Factory::new(10_000);
        let unsupported = (Unsupported::Disable, Unsupported::Disable);
        let nfa = nfa::from_regex(graph, &expression.alternatives, parser.max, unsupported, &mut factory)?;
        Ok(Made {
            nfa,
            partial: contains(&expression.alternatives, true),
        })
    })();
    match attempt {
        Err(Fail::Thrown) => Ok(Made {
            nfa: nfa::empty(graph, parser.max),
            partial: true,
        }),
        other => other,
    }
}

/// `NFA.fromRegex` of already parsed alternatives, as the partial NFAs are made.
pub fn from_alternatives(graph: &mut Graph, alternatives: &[Concat], max: u32) -> Result<Nfa, Fail> {
    let mut factory = Factory::new(10_000);
    nfa::from_regex(
        graph,
        alternatives,
        max,
        (Unsupported::Throw, Unsupported::Throw),
        &mut factory,
    )
}

/// `unionAll`: the only NFA itself, or a copy of the first with copies of the others unioned in.
pub fn union_all(graph: &mut Graph, nfas: &[&Nfa]) -> Result<Nfa, Fail> {
    let Some((first, rest)) = nfas.split_first() else {
        return Err(Fail::Refused);
    };
    if rest.is_empty() {
        return Ok((*first).clone());
    }
    let mut total = nfa::copy(graph, &mut Factory::new(10_000), first)?;
    for other in rest {
        nfa::union_copy(graph, &mut total, other)?;
    }
    Ok(total)
}

fn intersection(graph: &Graph, left: &Nfa, right: &Nfa) -> Result<Dfa, Fail> {
    let (made, product) = intersect::product(graph, left, right)?;
    dfa::from_nfa(&made, &product, MAX_DFA_NODES)
}

fn minimal(graph: &Graph, nfa: &Nfa) -> Result<Dfa, Fail> {
    Ok(dfa::minimize(&dfa::from_nfa(graph, nfa, MAX_DFA_NODES)?))
}

/// `isSubsetOf`: `false` where refa gives up.
pub fn is_subset_of(graph: &Graph, superset: &Nfa, subset: &Nfa) -> Result<bool, Fail> {
    let attempt = (|| {
        let both = dfa::minimize(&intersection(graph, superset, subset)?);
        equal(&both, &minimal(graph, subset)?)
    })();
    match attempt {
        Err(Fail::Thrown) => Ok(false),
        other => other,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relation {
    None,
    Equal,
    Subset,
    Superset,
    Unknown,
}

/// `getSubsetRelation` of two NFAs that hold their whole language.
pub fn subset_relation(graph: &Graph, left: &Nfa, right: &Nfa) -> Result<Relation, Fail> {
    let attempt = (|| {
        let both = dfa::minimize(&intersection(graph, left, right)?);
        let left = minimal(graph, left)?;
        let right = minimal(graph, right)?;
        Ok((equal(&left, &both)?, equal(&right, &both)?))
    })();
    Ok(match attempt {
        Ok((true, true)) => Relation::Equal,
        Ok((true, false)) => Relation::Subset,
        Ok((false, true)) => Relation::Superset,
        Ok((false, false)) => Relation::None,
        Err(Fail::Thrown) => Relation::Unknown,
        Err(Fail::Refused) => return Err(Fail::Refused),
    })
}

/// `getPartialSubsetRelation`: a partial NFA holds only part of its element's language.
pub fn partial_relation(graph: &Graph, left: &Made, right: (&Nfa, bool)) -> Result<Relation, Fail> {
    let relation = subset_relation(graph, &left.nfa, right.0)?;
    Ok(match (left.partial, right.1, relation) {
        (false, false, _) | (_, _, Relation::None | Relation::Unknown) => relation,
        (true, false, Relation::Equal | Relation::Superset) => Relation::Superset,
        (false, true, Relation::Equal | Relation::Subset) => Relation::Subset,
        _ => Relation::None,
    })
}
