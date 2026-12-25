//! `changed-columns.mts`: whether an update changes a column that the filter of a query reads.
use super::named;
use crate::typescript::rules::database::modules::ModuleScope;
use crate::typescript::rules::queries::chains::Step;
use crate::typescript::rules::queries::in_memory::rows::returned_expression;
use crate::typescript::rules::security_values::{
    call_name, is_function_node, resolve_constant, static_key, string_value, unwrapped,
};
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const CONDITION_GROUPS: [&str; 6] = ["and", "or", "not", "And", "Or", "Not"];
const CONDITION_KEYS: [&str; 6] = ["AND", "OR", "NOT", "$and", "$or", "$nor"];
const COMPARISONS: [&str; 19] = [
    "arrayContained",
    "arrayContains",
    "arrayOverlaps",
    "between",
    "eq",
    "gt",
    "gte",
    "ilike",
    "inArray",
    "isNotNull",
    "isNull",
    "like",
    "lt",
    "lte",
    "ne",
    "notBetween",
    "notIlike",
    "notInArray",
    "notLike",
];
const COMPARISON_SIZE: usize = 3;
const DATA_KEYS: [&str; 4] = ["data", "$set", "$unset", "$inc"];

static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new("[A-Za-z_][0-9A-Za-z_]*").expect("pattern"));

/// The steps of a query, and the names of all steps it gets, also those a branch adds.
pub struct Filtered<'s> {
    pub steps: Vec<Step<'s>>,
    pub names: Vec<Option<String>>,
}

/// The columns a part names and the parts to read next; `None` for a part that cannot be read.
type Part<'s> = Option<(Vec<String>, Vec<Node<'s>>)>;

fn words_of(text: &str) -> Vec<String> {
    WORD.find_iter(text)
        .map(|word| word.as_str().replace('_', "").to_lowercase())
        .collect()
}

fn collected<'s>(start: Vec<Node<'s>>, read: impl Fn(Node<'s>) -> Part<'s>) -> Option<HashSet<String>> {
    let mut pending = start;
    let mut columns = HashSet::new();
    let mut at = 0;
    while at < pending.len() {
        let (named, next) = read(pending[at])?;
        at += 1;
        columns.extend(named);
        for node in next {
            if !pending.contains(&node) {
                pending.push(node);
            }
        }
    }
    Some(columns)
}

fn resolved<'s>(module: &ModuleScope<'_, '_, 's>, node: Node<'s>) -> Node<'s> {
    let value = if node.is("SpreadElement") {
        node.node("argument").unwrap_or(node)
    } else {
        node
    };
    let target = unwrapped(value);
    unwrapped(resolve_constant(module.scopes, Some(target)).unwrap_or(target))
}

fn returned_part(function: Node) -> Part {
    returned_expression(function).map(|returned| (Vec::new(), vec![returned]))
}

fn choice_part(node: Node) -> Option<Vec<Node>> {
    match node.kind() {
        "ConditionalExpression" => Some(
            [node.node("consequent"), node.node("alternate")]
                .into_iter()
                .flatten()
                .collect(),
        ),
        "LogicalExpression" => {
            let left = node
                .node("left")
                .filter(|_| node.text("operator").as_deref() != Some("&&"));
            Some(left.into_iter().chain(node.node("right")).collect())
        }
        "ArrayExpression" => Some(node.nodes("elements")),
        _ => is_nothing(node).then(Vec::new),
    }
}

fn is_nothing(node: Node) -> bool {
    is_identifier(Some(node), "undefined") || (node.is("Literal") && node.text("raw").as_deref() == Some("null"))
}

fn is_text(node: Option<Node>) -> bool {
    string_value(node.map(unwrapped)).is_some()
}

fn is_group(property: Node) -> bool {
    property.is("Property") && static_key(property).is_some_and(|key| CONDITION_KEYS.contains(&key.as_str()))
}

fn condition_part<'s>(module: &ModuleScope<'_, '_, 's>, node: Node<'s>) -> Part<'s> {
    let target = resolved(module, node);
    if let Some(next) = choice_part(target) {
        return Some((Vec::new(), next));
    }
    if is_function_node(target) {
        return returned_part(target);
    }
    let words = |node: Node| words_of(module.source(node));
    match target.kind() {
        "ObjectExpression" => {
            let properties = target.nodes("properties");
            if properties
                .iter()
                .any(|property| property.is("Property") && static_key(*property).is_none())
            {
                return None;
            }
            let own = properties
                .iter()
                .filter(|property| !is_group(**property))
                .flat_map(|property| words(*property))
                .collect();
            let spreads = properties
                .iter()
                .copied()
                .filter(|property| property.is("SpreadElement"));
            let groups = properties
                .iter()
                .copied()
                .filter(|property| is_group(*property))
                .filter_map(|property| property.node("value"));
            Some((own, spreads.chain(groups).collect()))
        }
        "CallExpression" => {
            let name = call_name(target);
            let named = |names: &[&str]| name.as_deref().is_some_and(|name| names.contains(&name));
            let arguments = target.nodes("arguments");
            if named(&CONDITION_GROUPS) {
                return Some((Vec::new(), arguments));
            }
            let built = arguments.len() == COMPARISON_SIZE && is_text(arguments.first().copied());
            (built || named(&COMPARISONS)).then(|| (words(target), Vec::new()))
        }
        "TemplateLiteral" | "TaggedTemplateExpression" => Some((words(target), Vec::new())),
        _ => is_text(Some(target)).then(|| (words(target), Vec::new())),
    }
}

fn find_conditions<'s>(module: &ModuleScope<'_, '_, 's>, argument: Node<'s>) -> Vec<Node<'s>> {
    let options = resolved(module, argument);
    let properties = if options.is("ObjectExpression") {
        options.nodes("properties")
    } else {
        Vec::new()
    };
    let condition = |property: Node<'s>| {
        property
            .node("value")
            .filter(|_| static_key(property).as_deref() == Some("where"))
    };
    properties.into_iter().filter_map(condition).collect()
}

fn is_filter(name: Option<&str>) -> bool {
    name.is_some_and(|name| name.to_ascii_lowercase().contains("where"))
}

fn conditions_of<'s>(module: &ModuleScope<'_, '_, 's>, step: &Step<'s>) -> Vec<Node<'s>> {
    let name = step.name.as_deref();
    let mut arguments = step.call.nodes("arguments");
    if name.is_some_and(|name| name.starts_with("find")) {
        return arguments
            .into_iter()
            .flat_map(|argument| find_conditions(module, argument))
            .collect();
    }
    if !is_filter(name) {
        return Vec::new();
    }
    if is_text(arguments.first().copied()) {
        arguments.truncate(1);
    }
    arguments
}

fn filter_columns<'s>(module: &ModuleScope<'_, '_, 's>, query: &Filtered<'s>) -> Option<HashSet<String>> {
    let elsewhere = query
        .names
        .iter()
        .any(|name| is_filter(name.as_deref()) && !query.steps.iter().any(|step| step.name == *name));
    if elsewhere {
        return None;
    }
    collected(
        query
            .steps
            .iter()
            .flat_map(|step| conditions_of(module, step))
            .collect(),
        |node| condition_part(module, node),
    )
}

fn data_part<'s>(module: &ModuleScope<'_, '_, 's>, node: Node<'s>) -> Part<'s> {
    let target = resolved(module, node);
    if is_function_node(target) {
        return returned_part(target);
    }
    if let Some(text) = string_value(Some(target)) {
        return Some((words_of(&text), Vec::new()));
    }
    let properties = target.is("ObjectExpression").then(|| target.nodes("properties"))?;
    let keys: Vec<String> = properties
        .iter()
        .map(|property| static_key(*property))
        .collect::<Option<_>>()?;
    let is_data = |key: &String| DATA_KEYS.contains(&key.as_str());
    let data = properties
        .iter()
        .zip(&keys)
        .filter(|(_, key)| is_data(key))
        .filter_map(|(property, _)| property.node("value"))
        .collect();
    let plain = !keys.iter().any(|key| is_data(key) || key == "where");
    Some((
        if plain {
            keys.iter().flat_map(|key| words_of(key)).collect()
        } else {
            Vec::new()
        },
        data,
    ))
}

/// `dataOf`: the arguments that hold the new values of an update.
fn data_of<'s>(write: &Step<'s>, steps: &[Step<'s>]) -> Vec<Node<'s>> {
    let sets: Vec<&Step> = steps.iter().filter(|step| named(step, &["set"])).collect();
    if !sets.is_empty() {
        return sets
            .into_iter()
            .filter_map(|step| super::first_argument(step.call))
            .collect();
    }
    let arguments = write.call.nodes("arguments");
    let is_first = arguments.len() == 1 || is_text(arguments.first().copied());
    arguments.get(usize::from(!is_first)).copied().into_iter().collect()
}

/// `changesFilter`: also true when the filter or the new values cannot be read.
pub fn changes_filter<'s>(
    module: &ModuleScope<'_, '_, 's>,
    query: &Filtered<'s>,
    write: &Step<'s>,
    steps: &[Step<'s>],
) -> bool {
    let data = data_of(write, steps);
    if data.is_empty() {
        return true;
    }
    let (Some(read), Some(changed)) = (
        filter_columns(module, query),
        collected(data, |node| data_part(module, node)),
    ) else {
        return true;
    };
    !changed.is_disjoint(&read)
}
