//! `react-controlled-input` and `react-field-has-label`: form fields that are controlled and uncontrolled at once or
//! cannot be edited, and fields without a label.
use super::jsx::{
    attribute_named, element_name, has_spread, is_button_like_input_type, is_field_element, is_fixed_value_input_type,
    literal_of, literal_units,
};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const CONTROLLED: &str = "react-controlled-input";
const LABELLED: &str = "react-field-has-label";
const BOTH_VALUES: &str = "Pass either `value` (controlled, with `onChange`) or `defaultValue` (uncontrolled), not both. An exception fits only when a form library needs both on this field.";
const NO_HANDLER: &str = "A field with `value` or `checked` and no `onChange` cannot be edited. Add `onChange`, use `defaultValue`, or mark it `readOnly`. An exception fits only when a form library handles the change events.";
const UNLABELLED: &str = "Label this field: wrap it in `<label>`, give it an `id` that a `<label htmlFor>` points to, or set `aria-label`. An exception fits only when a wrapper labels it elsewhere.";
const CHANGE_ATTRIBUTES: [&str; 3] = ["onChange", "readOnly", "disabled"];
const ARIA_LABELS: [&str; 2] = ["aria-label", "aria-labelledby"];

static LABEL_COMPONENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Z][0-9A-Za-z_]*Label$|^Label$").expect("pattern"));

fn openings<'v>(context: &Context<'_, 'v>) -> Vec<Node<'v>> {
    context
        .estree
        .map(|(view, _)| view.nodes().filter(|node| node.is("JSXOpeningElement")).collect())
        .unwrap_or_default()
}

fn has(opening: Node, name: &str) -> bool {
    attribute_named(opening, name).is_some()
}

fn needs_handler(opening: Node) -> bool {
    let is_input = element_name(opening).as_deref() == Some("input");
    let value =
        has(opening, "value") && !(is_input && is_fixed_value_input_type(literal_of(attribute_named(opening, "type"))));
    value || (is_input && has(opening, "checked"))
}

fn check_controlled(context: &mut Context, opening: Node) {
    if !is_field_element(element_name(opening).as_deref()) || has_spread(opening) {
        return;
    }
    if has(opening, "value") && has(opening, "defaultValue") {
        context.report_range(CONTROLLED, opening.start(), Some(opening.end()), BOTH_VALUES.into());
    } else if needs_handler(opening) && CHANGE_ATTRIBUTES.iter().all(|name| !has(opening, name)) {
        context.report_range(CONTROLLED, opening.start(), Some(opening.end()), NO_HANDLER.into());
    }
}

#[derive(Default)]
struct LabelTargets {
    ids: HashSet<Vec<u16>>,
    dynamic: bool,
}

fn is_label_element(opening: Node) -> bool {
    let name = opening.node("name");
    let last = match name.filter(|name| name.is("JSXMemberExpression")) {
        Some(member) => member
            .node("property")
            .and_then(|property| property.name())
            .map(|name| name.into_owned()),
        None => element_name(opening),
    };
    last.is_some_and(|last| last == "label" || LABEL_COMPONENT.is_match(&last))
}

fn is_inside_label(opening: Node) -> bool {
    opening
        .ancestors()
        .any(|ancestor| ancestor.is("JSXElement") && ancestor.node("openingElement").is_some_and(is_label_element))
}

fn id_pointed_to(opening: Node, targets: &LabelTargets) -> bool {
    let Some(id) = attribute_named(opening, "id") else {
        return false;
    };
    match literal_units(literal_of(Some(id))) {
        None => true,
        Some(units) => targets.dynamic || targets.ids.contains(&units),
    }
}

fn is_labelled(opening: Node, targets: &LabelTargets) -> bool {
    let button_like = element_name(opening).as_deref() == Some("input")
        && is_button_like_input_type(literal_of(attribute_named(opening, "type")));
    has_spread(opening)
        || button_like
        || ARIA_LABELS.iter().any(|name| has(opening, name))
        || id_pointed_to(opening, targets)
        || is_inside_label(opening)
}

fn record_label_target(opening: Node, targets: &mut LabelTargets) {
    let Some(html_for) = attribute_named(opening, "htmlFor") else {
        return;
    };
    match literal_units(literal_of(Some(html_for))) {
        Some(units) => {
            targets.ids.insert(units);
        }
        None => targets.dynamic = true,
    }
}

pub fn check_controlled_input(context: &mut Context) {
    for opening in openings(context) {
        check_controlled(context, opening);
    }
}

pub fn check_field_has_label(context: &mut Context) {
    let mut targets = LabelTargets::default();
    let mut fields = Vec::new();
    for opening in openings(context) {
        record_label_target(opening, &mut targets);
        if is_field_element(element_name(opening).as_deref()) {
            fields.push(opening);
        }
    }
    for field in fields.into_iter().filter(|field| !is_labelled(*field, &targets)) {
        context.report_range(LABELLED, field.start(), Some(field.end()), UNLABELLED.into());
    }
}
