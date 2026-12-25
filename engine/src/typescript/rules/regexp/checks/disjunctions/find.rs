//! `findDuplication` of no-dupe-disjunctions: alternatives compared as written (`isCoveredNode`), then by language
//! (NFAs of each alternative against the union of the earlier ones it overlaps), then as prefixes when nothing
//! follows the parent.
use super::super::super::analysis::cache::Analysis;
use super::super::super::ast::{Id, Kind};
use super::super::super::automata::Fail;
use super::super::super::automata::languages::{self, Made, Relation};
use super::super::super::automata::nfa::{self, Graph, Nfa, intersect};
use super::super::super::automata::parser::Parser;
use super::covered::Covered;
use super::equal::equal_nodes;
use super::partial::{PartialParser, nested_alternatives};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Type {
    Duplicate,
    Subset,
    NestedSubset,
    PrefixSubset,
    PrefixNestedSubset,
    Superset,
    Overlap,
}

pub struct Found {
    pub kind: Type,
    pub alternative: Id,
    pub others: Vec<Id>,
    pub nested: Option<Id>,
}

pub struct Finder<'a, 'p, 'r> {
    pub analysis: &'a Analysis<'r>,
    pub parser: &'a mut Parser<'p>,
    pub covered: Covered<'a, 'r>,
    pub graph: Graph,
}

/// What refa throws and the plugin does not catch: the file goes back to ESLint.
fn uncaught<T>(result: Result<T, Fail>) -> Result<T, Fail> {
    result.map_err(|_| Fail::Refused)
}

fn found(kind: Type, alternative: Id, others: Vec<Id>) -> Found {
    Found {
        kind,
        alternative,
        others,
        nested: None,
    }
}

impl Finder<'_, '_, '_> {
    /// `findDuplicationAst`.
    pub fn by_ast(&mut self, alternatives: &[Id], nothing_after: bool, out: &mut Vec<Found>) -> Result<(), Fail> {
        for (index, alternative) in alternatives.iter().enumerate() {
            for other in &alternatives[..index] {
                if !self.covered.covers(*other, *alternative, nothing_after)? {
                    continue;
                }
                let kind = if equal_nodes(self.analysis, *other, *alternative) {
                    Type::Duplicate
                } else if nothing_after && !self.covered.covers(*other, *alternative, false)? {
                    Type::PrefixSubset
                } else {
                    Type::Subset
                };
                out.push(found(kind, *alternative, vec![*other]));
            }
        }
        Ok(())
    }

    fn overlapping(&self, nfa: &Nfa, previous: &[(Made, Id)]) -> Result<Vec<usize>, Fail> {
        let mut out = Vec::new();
        for (index, (other, _)) in previous.iter().enumerate() {
            if !uncaught(intersect::is_disjoint(&self.graph, nfa, &other.nfa))? {
                out.push(index);
            }
        }
        Ok(out)
    }

    fn union_of(&mut self, previous: &[(Made, Id)], overlapping: &[usize]) -> Result<Nfa, Fail> {
        let nfas: Vec<Nfa> = overlapping.iter().map(|at| previous[*at].0.nfa.clone()).collect();
        let refs: Vec<&Nfa> = nfas.iter().collect();
        uncaught(languages::union_all(&mut self.graph, &refs))
    }

    /// `findDuplicationNfa`.
    pub fn by_nfa(
        &mut self,
        alternatives: &[Id],
        overlap: bool,
        prefix: bool,
        out: &mut Vec<Found>,
    ) -> Result<(), Fail> {
        let mut previous: Vec<(Made, Id)> = Vec::new();
        for alternative in alternatives {
            let made = languages::to_nfa(&mut self.graph, self.parser, *alternative)?;
            let overlapping = self.overlapping(&made.nfa, &previous)?;
            if !overlapping.is_empty() {
                let others_nfa = self.union_of(&previous, &overlapping)?;
                let others_partial = overlapping.iter().any(|at| previous[*at].0.partial);
                let others: Vec<Id> = overlapping.iter().map(|at| previous[*at].1).collect();
                let pairs: Vec<(Nfa, Id)> = overlapping
                    .iter()
                    .map(|at| (previous[*at].0.nfa.clone(), previous[*at].1))
                    .collect();
                match languages::partial_relation(&self.graph, &made, (&others_nfa, others_partial))? {
                    Relation::Equal if others.len() == 1 => out.push(found(Type::Duplicate, *alternative, others)),
                    Relation::Equal | Relation::Subset => out.push(found(Type::Subset, *alternative, others)),
                    Relation::Superset => {
                        let mut all = vec![*alternative];
                        all.extend(&others);
                        if self.analysis.can_reorder(&all).map_err(|_| Fail::Refused)? {
                            out.extend(
                                others
                                    .iter()
                                    .map(|other| found(Type::Subset, *other, vec![*alternative])),
                            );
                        } else {
                            out.push(found(Type::Superset, *alternative, others));
                        }
                    }
                    Relation::None | Relation::Unknown => {
                        if let Some(nested) = self.nested_subset(&pairs, &others_nfa, *alternative)? {
                            out.push(nested);
                        } else if overlap {
                            let (product, _) = intersect::product(&self.graph, &made.nfa, &others_nfa)?;
                            if product.nodes.len() >= 10_000 {
                                return Err(Fail::Refused);
                            }
                            out.push(found(Type::Overlap, *alternative, others));
                        }
                    }
                }
            }
            previous.push((made, *alternative));
        }
        if prefix {
            self.by_prefix(&mut previous, out)?;
        }
        Ok(())
    }

    /// `findPrefixDuplicationNfa`: each alternative's NFA gets `[^]*` appended once it has been compared.
    fn by_prefix(&mut self, previous: &mut [(Made, Id)], out: &mut Vec<Found>) -> Result<(), Fail> {
        let Some(first) = previous.first() else { return Ok(()) };
        let all = nfa::all(&mut self.graph, first.0.nfa.max);
        for index in 0..previous.len() {
            let alternative = previous[index].1;
            if !previous[index].0.partial {
                let current = previous[index].0.nfa.clone();
                let overlapping = self.overlapping(&current, &previous[..index])?;
                if !overlapping.is_empty() {
                    let others_nfa = self.union_of(previous, &overlapping)?;
                    let others: Vec<Id> = overlapping.iter().map(|at| previous[*at].1).collect();
                    if languages::is_subset_of(&self.graph, &others_nfa, &current)? {
                        out.push(found(Type::PrefixSubset, alternative, others));
                    } else {
                        let pairs: Vec<(Nfa, Id)> = overlapping
                            .iter()
                            .map(|at| (previous[*at].0.nfa.clone(), previous[*at].1))
                            .collect();
                        if let Some(mut nested) = self.nested_subset(&pairs, &others_nfa, alternative)? {
                            nested.kind = Type::PrefixNestedSubset;
                            out.push(nested);
                        }
                    }
                }
            }
            uncaught(nfa::append(&mut self.graph, &mut previous[index].0.nfa, &all))?;
        }
        Ok(())
    }

    /// `tryFindNestedSubsetResult`: a nested alternative whose paths the others cover.
    fn nested_subset(
        &mut self,
        others: &[(Nfa, Id)],
        others_nfa: &Nfa,
        alternative: Id,
    ) -> Result<Option<Found>, Fail> {
        let pattern = self.analysis.pattern;
        let irregular = pattern
            .descendants(alternative)
            .any(|at| matches!(pattern.node(at).kind, Kind::Assertion(_) | Kind::Backreference));
        if irregular {
            return Ok(None);
        }
        let mut nested = Vec::new();
        nested_alternatives(pattern, alternative, &mut nested);
        let mut disjoint: HashSet<Id> = HashSet::new();
        for inner in nested {
            let max = self.parser.max;
            let parsed = PartialParser::new(self.parser, self.analysis, inner).parse(alternative);
            let nested_nfa = match parsed
                .and_then(|expression| languages::from_alternatives(&mut self.graph, &expression.alternatives, max))
            {
                Ok(made) => made,
                Err(Fail::Thrown) => continue,
                Err(Fail::Refused) => return Err(Fail::Refused),
            };
            if pattern.ancestors(inner).any(|ancestor| disjoint.contains(&ancestor)) {
                continue;
            }
            if uncaught(intersect::is_disjoint(&self.graph, others_nfa, &nested_nfa))? {
                disjoint.insert(inner);
                continue;
            }
            if languages::is_subset_of(&self.graph, others_nfa, &nested_nfa)? {
                let mut covering = Vec::new();
                for (nfa, id) in others {
                    if !uncaught(intersect::is_disjoint(&self.graph, nfa, &nested_nfa))? {
                        covering.push(*id);
                    }
                }
                return Ok(Some(Found {
                    kind: Type::NestedSubset,
                    alternative,
                    others: covering,
                    nested: Some(inner),
                }));
            }
        }
        Ok(None)
    }
}
