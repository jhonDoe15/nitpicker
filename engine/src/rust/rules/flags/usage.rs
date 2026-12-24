//! Which parameters only steer a condition, and which calls write a `bool` out.
use super::mentions::module;
use crate::rust::rules::support::{View, arguments, attributes, bound};

/// Setters and factories: their `bool` is the value they take, not a mode.
const NAMED_FOR_THE_VALUE: &[&str] = &["set_", "with_", "is_", "enable_", "toggle_", "from_"];
const FACTORIES: &[&str] = &["builder", "of"];

/// Attributes that leave a signature free to change; any other may hand it to a macro or another language.
const PLAIN_ATTRIBUTES: &[&str] = &[
    "inline",
    "must_use",
    "allow",
    "expect",
    "cfg",
    "doc",
    "deprecated",
    "cold",
];

/// Whether a function stands on its own: not a method or other member of an `impl` or `trait`, whose shape
/// something else may fix.
pub(super) fn is_free(view: &View, function: u32) -> bool {
    let holder = view.parent(function);
    holder.is_some_and(|holder| {
        let outer = view.parent(holder).map(|outer| view.kind(outer));
        !matches!(outer, Some("impl_item" | "trait_item"))
    })
}

fn is_public(view: &View, function: u32) -> bool {
    view.children(function)
        .iter()
        .any(|child| view.kind(*child) == "visibility_modifier" && view.text(*child) != "pub(self)")
}

fn is_fixed_from_outside(view: &View, function: u32) -> bool {
    let plain = |attribute: &str| {
        let inner = attribute.trim_start_matches("#[");
        let name = inner.split(['(', ']', ' ', '=']).next().unwrap_or_default();
        PLAIN_ATTRIBUTES.contains(&name)
    };
    let exported = view
        .children(function)
        .iter()
        .any(|child| view.kind(*child) == "function_modifiers" && view.text(*child).contains("extern"));
    exported || !attributes(view, function).into_iter().all(plain)
}

/// Whether every arm of a `match` names `true`, `false` or `_`, so that no arm takes the value along.
fn only_picks_arms(view: &View, matched: u32) -> bool {
    view.below(matched)
        .filter(|node| view.kind(*node) == "match_arm")
        .filter_map(|arm| view.field(arm, "pattern"))
        .all(|pattern| matches!(view.text(pattern), "true" | "false" | "_"))
}

/// Whether the value at `node` only decides which code runs, through `!`, `&&`, `||` and parentheses.
fn steers(view: &View, node: u32) -> bool {
    let Some(holder) = view.parent(node) else { return false };
    match view.kind(holder) {
        "if_expression" | "while_expression" => view.field(holder, "condition") == Some(node),
        "match_expression" => view.field(holder, "value") == Some(node) && only_picks_arms(view, holder),
        "parenthesized_expression" => steers(view, holder),
        "unary_expression" => view.marks(holder) == "!" && steers(view, holder),
        "binary_expression" => matches!(view.marks(holder), "&&" | "||") && steers(view, holder),
        _ => false,
    }
}

/// Whether every use of the name in the body steers a condition, and there is one.
fn is_flag(view: &View, body: u32, name: &str) -> bool {
    let inline = [format!("{{{name}}}"), format!("{{{name}:")];
    let mut used = false;
    for node in view.below(body) {
        match view.kind(node) {
            "identifier" if view.text(node) == name => {
                if !steers(view, node) {
                    return false;
                }
                used = true;
            }
            "shorthand_field_initializer" if view.text(node) == name => return false,
            "string_literal" if inline.iter().any(|form| view.text(node).contains(form.as_str())) => return false,
            "let_declaration" | "let_condition" => {
                let pattern = view.field(node, "pattern");
                if pattern.is_some_and(|pattern| bound(view, pattern).iter().any(|bound| bound == name)) {
                    return false;
                }
            }
            _ => {}
        }
    }
    used
}

/// The position, name and node of each `bool` parameter of a public function that only steers a condition.
pub(super) fn flag_parameters(view: &View, function: u32, name: &str) -> Vec<(usize, String, u32)> {
    let named = FACTORIES.contains(&name) || NAMED_FOR_THE_VALUE.iter().any(|prefix| name.starts_with(prefix));
    let (Some(list), Some(body)) = (view.field(function, "parameters"), view.field(function, "body")) else {
        return Vec::new();
    };
    if named || !is_public(view, function) || is_fixed_from_outside(view, function) {
        return Vec::new();
    }
    let parameters = view
        .children(list)
        .iter()
        .copied()
        .filter(|child| view.kind(*child) == "parameter");
    parameters
        .enumerate()
        .filter_map(|(position, parameter)| {
            let pattern = view.field(parameter, "pattern")?;
            let kind = view.field(parameter, "type")?;
            let found = view.kind(pattern) == "identifier" && view.text(kind) == "bool";
            let flag = view.text(pattern);
            (found && is_flag(view, body, flag)).then(|| (position, flag.to_string(), pattern))
        })
        .collect()
}

/// One argument of a call of a free function, with the module the call names and the `true` or `false` it writes, if
/// it writes one.
pub(super) struct Given {
    pub name: String,
    pub position: usize,
    pub through: Option<String>,
    pub literal: Option<String>,
}

/// The arguments of a call of a free function. `Type::name(..)` calls an associated function, not a free one.
pub(super) fn given(view: &View, call: u32) -> Vec<Given> {
    let Some(function) = view.field(call, "function") else {
        return Vec::new();
    };
    let function = match view.kind(function) {
        "generic_function" => view.field(function, "function").unwrap_or(function),
        _ => function,
    };
    let (name, through) = match view.kind(function) {
        "identifier" => (Some(view.text(function)), None),
        "scoped_identifier" => {
            let last = view
                .field(function, "path")
                .map(|path| module(view, path))
                .unwrap_or_default();
            let of_type = last.starts_with(|first: char| first.is_uppercase() || first == '<');
            let name = view.field(function, "name").filter(|_| !of_type);
            (name.map(|name| view.text(name)), Some(last))
        }
        _ => (None, None),
    };
    let Some(name) = name else { return Vec::new() };
    let literal = |argument: u32| (view.kind(argument) == "boolean_literal").then(|| view.text(argument).to_string());
    let given = arguments(view, call).into_iter().enumerate();
    given
        .map(|(position, argument)| Given {
            name: name.to_string(),
            position,
            through: through.map(String::from),
            literal: literal(argument),
        })
        .collect()
}
