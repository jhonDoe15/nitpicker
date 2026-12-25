//! no-lazy-ends and no-useless-non-capturing-group, which read the pattern and, with their default options, whether
//! the whole pattern is used or only its source.
use super::super::super::ast::{Id, Kind};
use super::super::super::run::Run;
use super::super::super::usage::{Usage, usage_of_pattern};
use super::super::classes::unwraps;
use crate::typescript::rules::support::static_value::Js;
use crate::typescript::rules::support::static_value::coerce::string_of;

const LAZY_ENDS: &str = "regexp/no-lazy-ends";
const NON_CAPTURING: &str = "regexp/no-useless-non-capturing-group";

pub fn check(run: &mut Run) {
    if !run.wants(LAZY_ENDS) && !run.wants(NON_CAPTURING) {
        return;
    }
    let Some((_, scopes)) = run.context.estree else { return };
    let whole = usage_of_pattern(scopes, run.regexp) == Usage::Whole;
    if whole && run.wants(LAZY_ENDS) {
        lazy_ends(run);
    }
    if run.wants(NON_CAPTURING) {
        for id in 0..run.pattern.nodes.len() {
            if run.pattern.node(id).kind == Kind::Group {
                non_capturing(run, id, whole);
            }
        }
    }
}

/// `extractLazyEndQuantifiers`: the lazy quantifiers each alternative ends with, through groups at the end.
fn lazy_end_quantifiers(run: &Run, alternatives: &[Id], found: &mut Vec<Id>) {
    for alternative in alternatives {
        let Some(&last) = run.pattern.children(*alternative).last() else {
            continue;
        };
        let node = run.pattern.node(last);
        match node.kind {
            Kind::Quantifier => {
                if !node.greedy && node.min != node.max {
                    found.push(last);
                } else if node.max == 1.0 {
                    let element = run.pattern.element(last);
                    if matches!(run.pattern.node(element).kind, Kind::Group | Kind::CapturingGroup) {
                        lazy_end_quantifiers(run, run.pattern.children(element), found);
                    }
                }
            }
            Kind::Group | Kind::CapturingGroup => lazy_end_quantifiers(run, run.pattern.children(last), found),
            _ => {}
        }
    }
}

fn lazy_ends(run: &mut Run) {
    let mut found = Vec::new();
    lazy_end_quantifiers(run, run.pattern.children(0), &mut found);
    for lazy in found {
        let min = run.pattern.node(lazy).min;
        let message = if min == 0.0 {
            "The quantifier and the quantified element can be removed because the quantifier is lazy and has a minimum of 0.".to_string()
        } else if min == 1.0 {
            "The quantifier can be removed because the quantifier is lazy and has a minimum of 1.".to_string()
        } else {
            let min = string_of(&Js::Num(min)).unwrap_or_default();
            format!(
                "The quantifier can be replaced with '{{{min}}}' because the quantifier is lazy and has a minimum of {min}."
            )
        };
        run.report_node(LAZY_ENDS, lazy, message);
    }
}

/// `isTopLevel`: the group is the whole pattern.
fn top_level(run: &Run, group: Id) -> bool {
    let Some(parent) = run.pattern.parent(group) else {
        return false;
    };
    let alone = run.pattern.node(parent).kind == Kind::Alternative && run.pattern.children(parent).len() == 1;
    alone
        && run.pattern.parent(parent).is_some_and(|holder| {
            run.pattern.node(holder).kind == Kind::Pattern && run.pattern.children(holder).len() == 1
        })
}

fn non_capturing(run: &mut Run, group: Id, whole: bool) {
    if !whole && top_level(run, group) {
        return;
    }
    let alternatives = run.pattern.children(group).to_vec();
    let parent = run.pattern.parent(group);
    if let [alternative] = alternatives.as_slice() {
        let elements = run.pattern.children(*alternative).to_vec();
        let Some(first) = elements.first() else { return };
        let quantified = parent.is_some_and(|parent| run.pattern.node(parent).kind == Kind::Quantifier);
        if quantified && (elements.len() > 1 || run.pattern.node(*first).kind == Kind::Quantifier) {
            return;
        }
        let raw = run.raw(*alternative);
        if !unwraps(run, group, &raw) {
            return;
        }
    } else {
        let Some(parent) = parent.filter(|parent| run.pattern.node(*parent).kind == Kind::Alternative) else {
            return;
        };
        if run.pattern.children(parent).len() != 1 {
            return;
        }
    }
    let start = run.pattern.node(group).start;
    let message = "Unexpected unnecessary non-capturing group. This group can be removed without changing the behaviour of the regex.";
    run.report(NON_CAPTURING, (start, start + 3), message.to_string());
}
