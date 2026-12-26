//! no-dupe-disjunctions with its default options (`report: "trivial"`, `reportExponentialBacktracking: "potential"`,
//! `reportUnreachable: "certain"`): alternatives of a pattern, group or lookaround that an earlier alternative makes
//! useless, and, where the parent may repeat, ambiguous alternatives that can backtrack exponentially.
mod covered;
mod equal;
mod find;
mod normal;
mod partial;

use super::super::analysis::matches_backward;
use super::super::ast::{Id, Kind, Look};
use super::super::automata::Fail;
use super::super::automata::nfa::Graph;
use super::super::automata::parser::Parser;
use super::super::run::{Run, mention};
use super::super::usage::{Usage, usage_of_pattern};
use covered::Covered;
use find::{Finder, Found, Type};
use std::collections::HashMap;

const RULE: &str = "regexp/no-dupe-disjunctions";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Maybe {
    False,
    True,
    Maybe,
}

struct Info {
    stared: Maybe,
    report_exp: bool,
    report_prefix: bool,
}

/// `getEffectiveMaximumRepetition(node) > 10`.
fn is_stared(run: &Run, node: Id) -> bool {
    let mut max = 1.0;
    for ancestor in run.pattern.ancestors(node) {
        let ancestor = run.pattern.node(ancestor);
        match ancestor.kind {
            Kind::Quantifier => {
                max *= ancestor.max;
                if max == 0.0 {
                    return false;
                }
            }
            Kind::Assertion(_) => break,
            _ => {}
        }
    }
    max > 10.0
}

/// `hasNothingAfterNode`.
fn nothing_after(run: &Run, node: Id) -> bool {
    let pattern = run.pattern;
    let backward = matches_backward(pattern, node);
    let mut at = node;
    loop {
        let kind = pattern.node(at).kind;
        if matches!(kind, Kind::Assertion(_) | Kind::Pattern) {
            return true;
        }
        let Some(parent) = pattern.parent(at) else { return true };
        if kind != Kind::Alternative {
            let holder = pattern.node(parent);
            if holder.kind == Kind::Quantifier {
                if holder.max > 1.0 {
                    return false;
                }
            } else {
                let last = if backward {
                    holder.children.first()
                } else {
                    holder.children.last()
                };
                if last != Some(&at) {
                    return false;
                }
            }
        }
        at = parent;
    }
}

fn info(run: &Run, node: Id, usage: Usage) -> Info {
    let unsure = matches!(usage, Usage::Partial | Usage::Mixed);
    let stared = if is_stared(run, node) {
        Maybe::True
    } else if unsure {
        Maybe::Maybe
    } else {
        Maybe::False
    };
    let after = if !nothing_after(run, node) {
        Maybe::False
    } else if unsure {
        Maybe::Maybe
    } else {
        Maybe::True
    };
    Info {
        stared,
        report_exp: stared != Maybe::False,
        report_prefix: after == Maybe::True,
    }
}

/// `filterResults` for `report: "trivial"`, then `deduplicateResults`.
fn kept(results: Vec<Found>, info: &Info) -> Vec<Found> {
    let mut results: Vec<Found> = results
        .into_iter()
        .filter(|result| match result.kind {
            Type::Duplicate | Type::Subset | Type::NestedSubset => true,
            Type::Overlap | Type::Superset => info.report_exp,
            Type::PrefixSubset | Type::PrefixNestedSubset => info.report_prefix,
        })
        .collect();
    results.sort_by_key(|result| result.kind);
    let mut seen: HashMap<Id, Type> = HashMap::new();
    results
        .into_iter()
        .filter(|result| match seen.get(&result.alternative) {
            None => {
                seen.insert(result.alternative, result.kind);
                true
            }
            Some(Type::PrefixSubset) if info.report_exp && result.kind != Type::PrefixSubset => {
                seen.insert(result.alternative, result.kind);
                true
            }
            Some(_) => false,
        })
        .collect()
}

fn is_parent(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Pattern | Kind::Group | Kind::CapturingGroup | Kind::Assertion(Look::Lookahead | Look::Lookbehind)
    )
}

pub fn check(run: &mut Run) {
    if !run.wants(RULE) {
        return;
    }
    let Some((_, scopes)) = run.context.estree else { return };
    let usage = usage_of_pattern(scopes, run.regexp);
    let parents: Vec<Id> = (0..run.pattern.nodes.len())
        .filter(|id| is_parent(run.pattern.node(*id).kind))
        .collect();
    let mut all = Vec::new();
    {
        let mut parser = Parser::new(run.pattern, run.flags);
        let mut finder = Finder {
            analysis: &run.analysis,
            parser: &mut parser,
            covered: Covered::new(&run.analysis),
            graph: Graph::default(),
        };
        for parent in parents {
            let info = info(run, parent, usage);
            let alternatives = run.pattern.children(parent).to_vec();
            finder.graph = Graph::default();
            let mut results = Vec::new();
            let found = finder
                .by_ast(&alternatives, info.report_prefix, &mut results)
                .and_then(|()| finder.by_nfa(&alternatives, info.report_exp, info.report_prefix, &mut results));
            if let Err(Fail::Refused | Fail::Thrown) = found {
                run.refused = true;
                return;
            }
            all.extend(kept(results, &info).into_iter().map(|result| (result, info.stared)));
        }
    }
    for (result, stared) in all {
        report(run, &result, stared);
    }
}

fn report(run: &mut Run, result: &Found, stared: Maybe) {
    let exp = match stared {
        Maybe::True => " This ambiguity is likely to cause exponential backtracking.",
        Maybe::Maybe => " This ambiguity might cause exponential backtracking.",
        Maybe::False => "",
    };
    let at = result.nested.unwrap_or(result.alternative);
    let cap = if run.pattern.has_descendant(at, Kind::CapturingGroup) {
        " Careful! This alternative contains capturing groups which might be difficult to remove."
    } else {
        ""
    };
    let raws: Vec<String> = result.others.iter().map(|other| run.raw(*other)).collect();
    let others = mention(&raws.join("|"));
    let nested = |run: &mut Run| -> (String, String) {
        let nested = result.nested.unwrap_or(result.alternative);
        let mentioned = match run.pattern.node(nested).kind {
            Kind::Alternative | Kind::StringAlternative => run.mention(nested),
            _ => run.mention_char(nested),
        };
        (run.mention(result.alternative), mentioned)
    };
    let message = match result.kind {
        Type::Duplicate => format!("Unexpected duplicate alternative. This alternative can be removed.{cap}{exp}"),
        Type::Subset => format!(
            "Unexpected useless alternative. This alternative is a strict subset of {others} and can be \
             removed.{cap}{exp}"
        ),
        Type::NestedSubset => {
            let (root, nested) = nested(run);
            format!(
                "Unexpected useless element. All paths of {root} that go through {nested} are a strict subset of \
                 {others}. This element can be removed.{cap}{exp}"
            )
        }
        Type::PrefixSubset => format!(
            "Unexpected useless alternative. This alternative is already covered by {others} and can be \
             removed.{cap}"
        ),
        Type::PrefixNestedSubset => {
            let (root, nested) = nested(run);
            format!(
                "Unexpected useless element. All paths of {root} that go through {nested} are already covered by \
                 {others}. This element can be removed.{cap}"
            )
        }
        Type::Superset => format!(
            "Unexpected superset. This alternative is a superset of {others}. It might be possible to remove the \
             other alternative(s).{cap}{exp}"
        ),
        Type::Overlap => {
            run.refused = true;
            return;
        }
    };
    run.report_node(RULE, at, message);
}
