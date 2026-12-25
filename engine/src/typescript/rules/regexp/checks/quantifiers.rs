//! Rules on quantifiers: confusing-quantifier, no-useless-quantifier, no-useless-two-nums-quantifier,
//! no-zero-quantifier, no-trivially-nested-quantifier.
use crate::typescript::rules::regexp::analysis::{is_empty, is_potentially_empty, is_zero_length};
use crate::typescript::rules::regexp::ast::{Id, Kind, Node};
use crate::typescript::rules::regexp::run::Run;
use crate::typescript::rules::support::static_value::Js;
use crate::typescript::rules::support::static_value::coerce::string_of;

const CONFUSING: &str = "regexp/confusing-quantifier";
const USELESS: &str = "regexp/no-useless-quantifier";
const TWO_NUMBERS: &str = "regexp/no-useless-two-nums-quantifier";
const ZERO: &str = "regexp/no-zero-quantifier";
const NESTED: &str = "regexp/no-trivially-nested-quantifier";

/// A quantifier's bounds, as `quantToString` reads them.
#[derive(Clone, Copy)]
pub struct Quant {
    pub min: f64,
    pub max: f64,
    pub greedy: Option<bool>,
}

fn number(value: f64) -> String {
    string_of(&Js::Num(value)).unwrap_or_default()
}

/// `quantToString`.
pub fn quant_text(quant: Quant) -> String {
    let value = if quant.min == 0.0 && quant.max == 1.0 {
        "?".to_string()
    } else if quant.min == 0.0 && quant.max.is_infinite() {
        "*".to_string()
    } else if quant.min == 1.0 && quant.max.is_infinite() {
        "+".to_string()
    } else if quant.min == quant.max {
        format!("{{{}}}", number(quant.min))
    } else if quant.max.is_infinite() {
        format!("{{{},}}", number(quant.min))
    } else {
        format!("{{{},{}}}", number(quant.min), number(quant.max))
    };
    if quant.greedy == Some(false) {
        format!("{value}?")
    } else {
        value
    }
}

/// `getQuantifierOffsets`: the quantifier's own text, after its element and before a lazy `?`.
pub fn quant_offsets(run: &Run, id: Id) -> (u32, u32) {
    let node = run.pattern.node(id);
    let element = run.pattern.node(run.pattern.element(id));
    (
        element.end - node.start,
        node.end - node.start - u32::from(!node.greedy),
    )
}

fn quant_of(node: &Node) -> Quant {
    Quant {
        min: node.min,
        max: node.max,
        greedy: Some(node.greedy),
    }
}

pub fn check(run: &mut Run) {
    for id in 0..run.pattern.nodes.len() {
        if run.pattern.node(id).kind != Kind::Quantifier {
            continue;
        }
        let node = run.pattern.node(id).clone();
        let element = run.pattern.element(id);
        let (low, high) = quant_offsets(run, id);
        if node.min > 0.0 && run.wants(CONFUSING) && is_potentially_empty(run.pattern, element, run.flags) {
            let proposal = quant_text(Quant {
                min: 0.0,
                ..quant_of(&node)
            });
            let message = format!(
                "This quantifier is confusing because its minimum is {} but it can match the empty string. Maybe replace it with `{proposal}` to reflect that it can match the empty string?",
                number(node.min)
            );
            run.report(CONFUSING, (node.start + low, node.start + high), message);
        }
        useless(run, id, &node, element);
        if node.min == node.max && run.wants(TWO_NUMBERS) {
            let text = run.text(node.start + low, node.start + high);
            if is_two_numbers(&text) {
                run.report(
                    TWO_NUMBERS,
                    (node.start + low, node.start + high),
                    format!("Unexpected quantifier '{text}'."),
                );
            }
        }
        if node.max == 0.0 {
            let message = if run.pattern.has_descendant(id, Kind::CapturingGroup) {
                "Unexpected zero quantifier. The quantifier and its quantified element do not affecting the pattern. Try to remove the elements but be careful because it contains at least one capturing group."
            } else {
                "Unexpected zero quantifier. The quantifier and its quantified element can be removed without affecting the pattern."
            };
            run.report_node(ZERO, id, message.to_string());
        }
        nested(run, id, &node, element);
    }
}

/// `^\{\d+,\d+\}$`.
fn is_two_numbers(text: &str) -> bool {
    let Some(inner) = text.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) else {
        return false;
    };
    let Some((low, high)) = inner.split_once(',') else {
        return false;
    };
    [low, high]
        .iter()
        .all(|digits| !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit()))
}

fn useless(run: &mut Run, id: Id, node: &Node, element: Id) {
    if !run.wants(USELESS) {
        return;
    }
    let message = if node.min == 1.0 && node.max == 1.0 {
        "Unexpected useless quantifier."
    } else if is_empty(run.pattern, element, run.flags) {
        "Unexpected useless quantifier. The quantified element doesn't consume or assert characters."
    } else if node.min == 0.0 && node.max == 1.0 && node.greedy && is_potentially_empty(run.pattern, element, run.flags)
    {
        "Unexpected useless quantifier. The quantified element can already accept the empty string, so this quantifier is redundant."
    } else if node.min >= 1.0 && is_zero_length(run.pattern, element, run.flags) {
        "Unexpected useless quantifier. The quantified element doesn't consume characters."
    } else {
        return;
    };
    run.report_node(USELESS, id, message.to_string());
}

fn is_trivial(node: &Node) -> bool {
    node.min == node.max && (node.min == 0.0 || node.min == 1.0)
}

/// `getCombinedQuant`: one quantifier for a quantified group holding only a quantified element.
fn combined(parent: &Node, child: &Node) -> Option<Quant> {
    if parent.max == 0.0 || child.max == 0.0 || parent.greedy != child.greedy {
        return None;
    }
    let (a, b, c, d) = (child.min, child.max, parent.min, parent.max);
    let fits = if b.is_infinite() && c == 0.0 {
        a <= 1.0
    } else {
        c == d || b * c + 1.0 >= a * (c + 1.0)
    };
    fits.then_some(Quant {
        min: a * c,
        max: b * d,
        greedy: Some(parent.greedy),
    })
}

/// `getSimplifiedChildQuant`.
fn simplified(parent: &Node, child: &Node) -> Option<Quant> {
    if parent.max == 0.0 || child.max == 0.0 || parent.greedy != child.greedy {
        return None;
    }
    let mut min = child.min;
    let mut max = child.max;
    if min == 0.0 && parent.min == 0.0 {
        min = 1.0;
    }
    if parent.max.is_infinite() && (min == 0.0 || min == 1.0) && max > 1.0 {
        max = 1.0;
    }
    Some(Quant {
        min,
        max,
        greedy: Some(child.greedy),
    })
}

/// no-trivially-nested-quantifier.
fn nested(run: &mut Run, id: Id, node: &Node, element: Id) {
    if !run.wants(NESTED) || is_trivial(node) || run.pattern.node(element).kind != Kind::Group {
        return;
    }
    let alternatives = run.pattern.children(element).to_vec();
    for alternative in &alternatives {
        let [single] = run.pattern.children(*alternative) else {
            continue;
        };
        let child = run.pattern.node(*single).clone();
        if child.kind != Kind::Quantifier || is_trivial(&child) {
            continue;
        }
        if alternatives.len() == 1 {
            let Some(quant) = combined(node, &child) else { continue };
            let message = format!(
                "These two quantifiers are trivially nested and can be replaced with '{}'.",
                quant_text(quant)
            );
            run.report_node(NESTED, id, message);
            continue;
        }
        let Some(quant) = simplified(node, &child) else {
            continue;
        };
        if quant.min == child.min && quant.max == child.max {
            continue;
        }
        let message = if quant.min == 1.0 && quant.max == 1.0 {
            "This nested quantifier can be removed.".to_string()
        } else {
            format!(
                "This nested quantifier can be simplified to '{}'.",
                quant_text(Quant { greedy: None, ..quant })
            )
        };
        run.report_node(NESTED, *single, message);
    }
}
