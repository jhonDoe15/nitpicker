//! What the messages about branches say.
use super::arms::{Arm, Group, Kind};
use super::ends::{End, SharedEnd};
use crate::near::text::list_names;

/// The line of a place, or what JavaScript writes where there is none.
pub fn line(start: Option<i64>) -> String {
    start.map_or_else(|| "undefined".to_string(), |line| line.to_string())
}

fn arm_name(arm: &Arm) -> String {
    let line = line(arm.start);
    arm.condition.map_or_else(
        || format!("`else` (line {line})"),
        |condition| {
            format!(
                "`{}` (line {line})",
                condition.text.as_deref().unwrap_or("its condition")
            )
        },
    )
}

/// Whether Java and Kotlin forbid the arm to share its label with another one.
fn needs_own_label(arm: &Arm) -> bool {
    let labels = arm.labels.unwrap_or_default();
    let mut parts = labels.iter().flat_map(|label| &label.children);
    arm.is_default || parts.any(|part| part.literal.as_deref() == Some("null"))
}

fn keeps_default_apart(file: &str) -> bool {
    matches!(file.rsplit_once('.'), Some((_, "java" | "kt" | "kts")))
}

/// The subject and the fix for arms with the same body.
pub fn repeated(file: &str, group: &Group, arms: &[&Arm], are_consecutive: bool) -> (String, String) {
    let lines = || list_names(&arms.iter().map(|arm| line(arm.start)).collect::<Vec<_>>());
    let (subject, fix) = if group.kind == Kind::Ternary {
        (
            format!(
                "Both branches of the ternary on line {} are the same",
                line(group.node.start)
            ),
            "Use the value without the ternary, or change the branch that was meant to differ.",
        )
    } else if group.node.value_is("select") {
        (
            format!("The cases on lines {} of the select have the same body", lines()),
            "Move the shared body into one function and call it from each case, or change the case that was meant to \
             differ.",
        )
    } else if group.kind == Kind::Switch {
        let fix = if keeps_default_apart(file) && arms.iter().any(|arm| needs_own_label(arm)) {
            "Check whether these cases should behave alike and change any that should differ."
        } else {
            "Merge their labels into one case, or change the case that was meant to differ."
        };
        (format!("The cases on lines {} have the same body", lines()), fix)
    } else {
        let names: Vec<String> = arms.iter().map(|arm| arm_name(arm)).collect();
        let fix = if are_consecutive {
            "Merge them into one arm, or change the arm that was meant to differ."
        } else {
            "Keep the conditions in order and extract the shared behavior, or change the arm that should differ."
        };
        (format!("The arms for {} have the same body", list_names(&names)), fix)
    };
    (subject, fix.to_string())
}

/// The subject and the fix for statements that every arm of the group shares.
pub fn shared(group: &Group, shared: &SharedEnd) -> (String, String) {
    let construct = if group.kind == Kind::When { "`when`" } else { "`if`" };
    let (verb, place) = match shared.end {
        End::Start => ("starts", "before"),
        End::End => ("ends", "after"),
    };
    let (statements, them) = if shared.count == 1 {
        ("statement".to_string(), "it")
    } else {
        (format!("{} statements", shared.count), "them")
    };
    (
        format!(
            "Every arm of the {construct} on line {} {verb} with the same {statements}",
            line(group.node.start)
        ),
        format!("Move {them} {place} the {construct}."),
    )
}
