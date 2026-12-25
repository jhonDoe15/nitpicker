//! optimal-quantifier-concatenation: a quantifier the quantifiers before it make partly useless, or two adjacent
//! elements that one quantifier says.
use super::pairs::{Found, Pairs};
use super::simplify::{can_simplify, replacement};
use super::{cause, has_capturing_group, quoted};
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::automata::parser::Parser;
use crate::typescript::rules::regexp::run::Run;
use std::cell::RefCell;

const RULE: &str = "regexp/optimal-quantifier-concatenation";

/// The capturing groups around an element, the same list for elements in the same groups.
fn groups_around(run: &Run, id: Id) -> Vec<Id> {
    run.pattern
        .ancestors(id)
        .filter(|at| run.pattern.node(*at).kind == Kind::CapturingGroup)
        .collect()
}

fn events(run: &Run, id: Id, out: &mut Vec<(Id, bool)>) {
    out.push((id, false));
    for child in run.pattern.children(id) {
        events(run, *child, out);
    }
    out.push((id, true));
}

pub fn check(run: &mut Run) {
    if !run.wants(RULE) {
        return;
    }
    let mut order = Vec::new();
    events(run, 0, &mut order);
    let mut simplified: Vec<Id> = Vec::new();
    let parser = RefCell::new(Parser::new(run.pattern, run.flags));
    for (id, leaving) in order {
        match (run.pattern.node(id).kind, leaving) {
            (Kind::Quantifier, false) => quantifier(run, &parser, id, &mut simplified),
            (Kind::Alternative, true) => alternative(run, id, &simplified),
            _ => {}
        }
    }
}

fn quantifier(run: &mut Run, parser: &RefCell<Parser>, id: Id, simplified: &mut Vec<Id>) {
    let Some(dependencies) = can_simplify(&run.analysis, parser, id) else {
        return;
    };
    let stack = groups_around(run, id);
    let crosses = dependencies.iter().any(|at| groups_around(run, *at) != stack);
    let min = run.pattern.node(id).min;
    let removes = min == 0.0 && has_capturing_group(run, id);
    let involves = removes || crosses;
    simplified.push(id);
    simplified.extend(&dependencies);
    let cause = cause(run, &dependencies);
    let fix = replacement(&run.analysis, id).unwrap_or_else(|| {
        run.refused = true;
        String::new()
    });
    let quant = run.mention(id);
    let message = if min == 0.0 {
        let cap = match (involves, removes) {
            (false, _) => "",
            (true, true) => " This cannot be fixed automatically because it removes a capturing group.",
            (true, false) => " This cannot be fixed automatically because it involves a capturing group.",
        };
        format!("{quant} can be removed because it is already included by {cause}.{cap}")
    } else {
        let cap = if involves {
            " This cannot be fixed automatically because it involves a capturing group."
        } else {
            ""
        };
        format!("{quant} can be replaced with {} because of {cause}.{cap}", quoted(&fix))
    };
    run.report_node(RULE, id, message);
}

fn alternative(run: &mut Run, id: Id, simplified: &[Id]) {
    let elements = run.pattern.children(id).to_vec();
    let done = |run: &Run, element: Id| {
        simplified
            .iter()
            .any(|at| run.pattern.descendants(*at).contains(&element))
    };
    for pair in elements.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        if done(run, left) || done(run, right) {
            continue;
        }
        let found = Pairs {
            analysis: &run.analysis,
        }
        .replacement(left, right);
        let Some(found) = found else {
            run.refused = true;
            return;
        };
        let Some(found) = found else { continue };
        let cap = if has_capturing_group(run, left) || has_capturing_group(run, right) {
            " This cannot be fixed automatically because it might change or remove a capturing group."
        } else {
            ""
        };
        match found {
            Found::Both { message, raw } => {
                let (l, r, fix) = (run.mention(left), run.mention(right), quoted(&raw));
                let text = match message {
                    "combine" => format!("{l} and {r} can be combined into one quantifier {fix}.{cap}"),
                    "removeLeft" => format!("{l} can be removed because it is already included by {r}.{cap}"),
                    "removeRight" => format!("{r} can be removed because it is already included by {l}.{cap}"),
                    _ => format!("{l} and {r} can be replaced with {fix}.{cap}"),
                };
                let (start, end) = (run.pattern.node(left).start, run.pattern.node(right).end);
                run.report(RULE, (start, end), text);
            }
            Found::Nested {
                message,
                raw,
                nested,
                dominate,
            } => {
                let (n, d, fix) = (run.mention(nested), run.mention(dominate), quoted(&raw));
                let text = if message == "nestedRemove" {
                    format!("{n} can be removed because of {d}.{cap}")
                } else {
                    format!("{n} can be replaced with {fix} because of {d}.{cap}")
                };
                run.report_node(RULE, nested, text);
            }
        }
    }
}
