//! Rules on `v` character classes: no-useless-set-operand, no-useless-string-literal; and `mightCreateNewElement`.
use crate::typescript::rules::regexp::analysis::chars::element::unicode_set;
use crate::typescript::rules::regexp::analysis::chars::unicode_set::UnicodeSet;
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::run::Run;
use regex::Regex;
use std::sync::LazyLock;

const SET_OPERAND: &str = "regexp/no-useless-set-operand";
const STRING_LITERAL: &str = "regexp/no-useless-string-literal";

pub fn check(run: &mut Run) {
    for id in 0..run.pattern.nodes.len() {
        let node = run.pattern.node(id);
        match node.kind {
            Kind::StringAlternative if node.children.len() == 1 => {
                run.report_node(
                    STRING_LITERAL,
                    id,
                    "Unexpected string disjunction of single character.".to_string(),
                );
            }
            Kind::ClassIntersection | Kind::ClassSubtraction if run.flags.unicode_sets && run.wants(SET_OPERAND) => {
                if operation(run, id).is_none() {
                    run.refused = true;
                }
            }
            _ => {}
        }
    }
}

fn set(run: &Run, id: Id) -> Option<UnicodeSet> {
    unicode_set(run.pattern, id, run.flags)
}

/// `getFlatElements`: the elements of an operand that can be removed one by one.
fn flat_elements(run: &Run, id: Id) -> Vec<Id> {
    let pattern = run.pattern;
    let node = pattern.node(id);
    match node.kind {
        Kind::ClassStringDisjunction => node.children.clone(),
        Kind::CharacterClass => {
            let mut nested = Vec::new();
            for &element in &node.children {
                let inner = pattern.node(element);
                match inner.kind {
                    Kind::ClassStringDisjunction => nested.extend(inner.children.iter().copied()),
                    Kind::CharacterClass => {
                        if !inner.negate {
                            nested.extend(inner.children.iter().copied());
                        }
                        nested.push(element);
                    }
                    _ => nested.push(element),
                }
            }
            nested
        }
        _ => Vec::new(),
    }
}

fn removable(run: &Run, id: Id, other: &UnicodeSet) -> Option<Vec<Id>> {
    let mut found = Vec::new();
    for element in flat_elements(run, id) {
        if other.is_disjoint_with(&set(run, element)?) {
            found.push(element);
        }
    }
    Some(found)
}

fn operation(run: &mut Run, id: Id) -> Option<()> {
    let [left, right] = run.pattern.children(id) else {
        return None;
    };
    let (left, right) = (*left, *right);
    let (left_set, right_set) = (set(run, left)?, set(run, right)?);
    let (left_raw, right_raw) = (run.raw(left), run.raw(right));
    let intersection = run.pattern.node(id).kind == Kind::ClassIntersection;
    let whole = if left_set.is_disjoint_with(&right_set) {
        Some(if intersection {
            format!(
                "'{left_raw}' and '{right_raw}' are disjoint, so the result of the intersection is always going to be the empty set."
            )
        } else {
            format!("'{left_raw}' and '{right_raw}' are disjoint, so the subtraction doesn't do anything.")
        })
    } else if left_set.is_subset_of(&right_set) {
        Some(if intersection {
            subset(&left_raw, &right_raw)
        } else {
            format!(
                "'{left_raw}' is a subset of '{right_raw}', so the result of the subtraction is always going to be the empty set."
            )
        })
    } else if intersection && right_set.is_subset_of(&left_set) {
        Some(subset(&right_raw, &left_raw))
    } else {
        None
    };
    if let Some(message) = whole {
        run.report_node(SET_OPERAND, id, message);
        return Some(());
    }
    let mut elements = removable(run, right, &left_set)?;
    if intersection {
        elements.extend(removable(run, left, &right_set)?);
    }
    for element in elements {
        let raw = run.raw(element);
        run.report_node(
            SET_OPERAND,
            element,
            format!("'{raw}' can be removed without changing the result of the subtraction."),
        );
    }
    Some(())
}

fn subset(sub: &str, whole: &str) -> String {
    format!("'{sub}' is a subset of '{whole}', so the result of the intersection is always going to be '{sub}'.")
}

/// `mightCreateNewElement`: whether writing `after` right after `before` can make a new escape or element.
pub fn might_create_new_element(before: &str, after: &str) -> bool {
    static CHECKS: LazyLock<Vec<(Regex, Regex)>> = LazyLock::new(|| {
        let lead = r"(?:^|[^\\])(?:\\{2})*";
        let pairs: [(String, &str); 12] = [
            (
                format!(r"{lead}\\(?:x[0-9A-Fa-f]?|u[0-9A-Fa-f]{{0,3}})$"),
                r"(?i)^[0-9a-f]",
            ),
            (format!(r"{lead}\\u$"), r"(?i)^\{[0-9a-f]*(?:\}(?s:.)*)?$"),
            (format!(r"{lead}\\u\{{[0-9a-f]*$"), r"(?i)^(?:[0-9a-f]+\}?|\})"),
            (format!(r"{lead}\\0[0-7]?$"), r"^[0-7]"),
            (format!(r"{lead}\\[1-7]$"), r"^[0-7]"),
            (format!(r"{lead}\\[1-9][0-9]*$"), r"^[0-9]"),
            (format!(r"{lead}\\k$"), r"^<"),
            (format!(r"{lead}\\k<[^<>]*$"), r"(?s)^.*"),
            (format!(r"(?i){lead}\\p$"), r"^\{[0-9A-Za-z_=]*(?:\}(?s:.)*)?$"),
            (
                format!(r"(?i){lead}\\p\{{[0-9A-Za-z_=]*$"),
                r"^[0-9A-Za-z_=]+(?:\}(?s:.)*)?$|^\}",
            ),
            (format!(r"{lead}\{{[0-9]*$"), r"^[0-9,}]"),
            (format!(r"{lead}\{{[0-9]+,$"), r"^(?:[0-9]+(?:\}|$)|\})"),
        ];
        let mut checks: Vec<(Regex, Regex)> = pairs
            .iter()
            .map(|(before, after)| (Regex::new(before).expect("before"), Regex::new(after).expect("after")))
            .collect();
        checks.push((
            Regex::new(&format!(r"{lead}\{{[0-9]+,[0-9]*$")).expect("before"),
            Regex::new(r"^\}").expect("after"),
        ));
        checks
    });
    static CONTROL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[a-z]").expect("control"));
    if before.ends_with("\\c") && CONTROL.is_match(after) {
        return true;
    }
    CHECKS
        .iter()
        .any(|(first, second)| first.is_match(before) && second.is_match(after))
}
