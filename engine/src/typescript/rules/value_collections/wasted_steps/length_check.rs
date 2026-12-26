//! `lengthCheck` of `array-steps.mts`.
use super::method_call;
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::{member_name, unwrapped};
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::fixes::fixing;
use crate::typescript::rules::value_collections::fixes::steps::length_check_fix;
use crate::wording::mirrored_comparison;

const NON_EMPTY: &[&str] = &[">0", "!==0", "!=0", ">=1"];
const EMPTY: &[&str] = &["===0", "==0", "<1"];
const CALLS: &[&str] = &[
    "CallExpression",
    "NewExpression",
    "TaggedTemplateExpression",
    "AwaitExpression",
];

fn length_read(node: Node) -> Option<Node> {
    let value = unwrapped(node);
    (value.is("MemberExpression")
        && !value.flag("computed")
        && !value.flag("optional")
        && member_name(value).as_deref() == Some("length"))
    .then_some(value)
}

fn has_call(node: Node) -> bool {
    let mut pending = vec![node];
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        if CALLS.contains(&current.kind()) {
            return true;
        }
        pending.extend(
            ["object", "property", "expression"]
                .iter()
                .filter_map(|key| current.node(key)),
        );
    }
    false
}

fn count_text(count: f64) -> String {
    if count == 0.0 {
        "0".to_string()
    } else if count == 1.0 {
        "1".to_string()
    } else {
        format!("{count:?}")
    }
}

fn length_test<'a>(node: Node, text: &'a str) -> Option<(&'a str, String)> {
    let test = unwrapped(node);
    if !test.is("BinaryExpression") {
        return None;
    }
    let (left, right) = (test.node("left")?, test.node("right")?);
    let on_left = length_read(left).is_some();
    let (length, bound) = if on_left { (left, right) } else { (right, left) };
    let operator = test.text("operator")?;
    let operator = if on_left {
        operator.as_ref()
    } else {
        mirrored_comparison(operator.as_ref())
    };
    let count = super::number_value(Some(bound));
    let read = length_read(length)?;
    let count = count?;
    let object = unwrapped(read.node("object")?);
    Some((
        &text[object.start() as usize..object.end() as usize],
        format!("{operator}{}", count_text(count)),
    ))
}

pub fn length_check<'v>(context: &Context, logical: Node<'v>) -> Option<(Node<'v>, String, Fixes)> {
    let text = context.file.text;
    let operator = logical.text("operator")?;
    if operator == "??" {
        return None;
    }
    let and = operator == "&&";
    let method = if and { "some" } else { "every" };
    let tests = if and { NON_EMPTY } else { EMPTY };
    let left = logical.node("left")?;
    let (receiver, test) = length_test(left, text)?;
    let (_, called) = method_call(logical.node("right")?, method)?;
    let same = tests.contains(&test.as_str())
        && !has_call(called)
        && &text[called.start() as usize..called.end() as usize] == receiver;
    same.then(|| {
        (
            left,
            format!(
                "`{method}` already answers {} for an empty array, so this length check adds nothing. Drop it.",
                !and
            ),
            fixing(length_check_fix(context, logical, called)),
        )
    })
}
