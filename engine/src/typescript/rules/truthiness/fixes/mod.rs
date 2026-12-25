//! The suggestions typescript-eslint's `strict-boolean-expressions` offers with a report
//! (`getSuggestionsForConditionError`): a comparison, a default or a cast wrapped around the condition, or around
//! the `!` that negates it.
pub mod predicate;

use super::options::Problem;
use super::variants::constituents;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Suggestion;
use crate::typescript::rules::support::fixes::wrapping::wrapping;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;

/// Whether a suggestion wraps the `!` around the condition or the condition itself.
#[derive(Clone, Copy)]
enum Around {
    Negation,
    Condition,
}

type Offer = (&'static str, Around, &'static str);

const CAST: Offer = ("conditionFixCastBoolean", Around::Condition, "Boolean({})");
const NOT_CAST: Offer = ("conditionFixCastBoolean", Around::Negation, "!Boolean({})");
const IS_NULLISH: Offer = ("conditionFixCompareNullish", Around::Negation, "{} == null");
const NOT_NULLISH: Offer = ("conditionFixCompareNullish", Around::Condition, "{} != null");

fn offers(problem: Problem, negated: bool, array_length: bool) -> Vec<Offer> {
    use Around::{Condition, Negation};
    match (problem, negated) {
        (Problem::Any, _) => vec![CAST],
        (Problem::NullableBoolean, true) => {
            vec![
                ("conditionFixDefaultFalse", Condition, "{} ?? false"),
                ("conditionFixCompareFalse", Negation, "{} === false"),
            ]
        }
        (Problem::NullableBoolean, false) => {
            vec![
                ("conditionFixDefaultFalse", Condition, "{} ?? false"),
                ("conditionFixCompareTrue", Condition, "{} === true"),
            ]
        }
        (Problem::NullableEnum | Problem::NullableObject, true) => vec![IS_NULLISH],
        (Problem::NullableEnum | Problem::NullableObject, false) => vec![NOT_NULLISH],
        (Problem::NullableNumber, true) => {
            vec![IS_NULLISH, ("conditionFixDefaultZero", Condition, "{} ?? 0"), NOT_CAST]
        }
        (Problem::NullableNumber, false) => vec![NOT_NULLISH, ("conditionFixDefaultZero", Condition, "{} ?? 0"), CAST],
        (Problem::NullableString, true) => vec![
            IS_NULLISH,
            ("conditionFixDefaultEmptyString", Condition, "{} ?? \"\""),
            NOT_CAST,
        ],
        (Problem::NullableString, false) => vec![
            NOT_NULLISH,
            ("conditionFixDefaultEmptyString", Condition, "{} ?? \"\""),
            CAST,
        ],
        (Problem::Number, true) if array_length => vec![("conditionFixCompareArrayLengthZero", Negation, "{} === 0")],
        (Problem::Number, false) if array_length => {
            vec![("conditionFixCompareArrayLengthNonzero", Condition, "{} > 0")]
        }
        (Problem::Number, true) => {
            vec![
                ("conditionFixCompareZero", Negation, "{} === 0"),
                ("conditionFixCompareNaN", Negation, "Number.isNaN({})"),
                NOT_CAST,
            ]
        }
        (Problem::Number, false) => {
            vec![
                ("conditionFixCompareZero", Condition, "{} !== 0"),
                ("conditionFixCompareNaN", Condition, "!Number.isNaN({})"),
                CAST,
            ]
        }
        (Problem::String, true) => vec![
            ("conditionFixCompareStringLength", Negation, "{}.length === 0"),
            ("conditionFixCompareEmptyString", Negation, "{} === \"\""),
            NOT_CAST,
        ],
        (Problem::String, false) => vec![
            ("conditionFixCompareStringLength", Condition, "{}.length > 0"),
            ("conditionFixCompareEmptyString", Condition, "{} !== \"\""),
            CAST,
        ],
        (Problem::Object | Problem::Nullish | Problem::Other, _) => Vec::new(),
    }
}

fn negation(node: Node) -> Option<Node> {
    node.parent()
        .filter(|parent| parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("!"))
}

/// `isArrayLengthExpression`: `.length` of a value whose type, its constraint taken, is an array or a union of them.
fn is_array_length(types: &mut Types, node: Node) -> bool {
    let named = node
        .node("property")
        .and_then(|property| property.name())
        .is_some_and(|name| name == "length");
    let Some(object) = node
        .node("object")
        .filter(|_| node.is("MemberExpression") && !node.flag("computed") && named)
    else {
        return false;
    };
    let Some(found) = super::calls::constrained(types, object) else {
        types.refuse("no type for the object of a length");
        return false;
    };
    constituents(types, &found).iter().all(|part| types.is_array_type(part))
}

/// `getSuggestionsForConditionError(node, problem)`.
pub fn suggestions(context: &Context, types: &mut Types, node: Node, problem: Problem) -> Vec<Suggestion> {
    let negated = negation(node);
    let array_length = problem == Problem::Number && is_array_length(types, node);
    offers(problem, negated.is_some(), array_length)
        .into_iter()
        .map(|(message_id, around, template)| {
            let outer = match around {
                Around::Negation => negated.unwrap_or(node),
                Around::Condition => node,
            };
            let edit = wrapping(context, outer, node, |code| template.replace("{}", code));
            Suggestion {
                message_id: message_id.to_string(),
                data: None,
                edits: vec![edit],
            }
        })
        .collect()
}
