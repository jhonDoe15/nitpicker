//! `lazyRelationFix`: the `addRelation` suggestion, which names the relation in the `relations` option of the
//! `find` or `findAndCount` call that loads the items, unless that join would also multiply another collection.
use super::queries::QueryOrigin;
use super::schema::Relation;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::{
    adding_property, appending_argument, has_comment_in, is_plain_object, key_name, text_of,
};
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const FINDERS: [&str; 2] = ["find", "findAndCount"];
const BLOCKING_KEYS: [&str; 4] = ["select", "join", "loadRelationIds", "relationLoadStrategy"];
const RELATIONS: &str = "relations";
static IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z_$][A-Za-z0-9_$]*$").expect("pattern"));

fn name_of_element(element: Option<Node>) -> Option<String> {
    let element = element.filter(|element| element.is("Literal"))?;
    match element.get("value") {
        Value::Text(..) => element.text("value").map(Cow::into_owned),
        _ => None,
    }
}

fn loaded_names(relations: Option<Node>) -> Option<Vec<String>> {
    let Some(relations) = relations else {
        return Some(Vec::new());
    };
    if relations.is("ArrayExpression") {
        return relations.list("elements").into_iter().map(name_of_element).collect();
    }
    if is_plain_object(Some(relations)) {
        return relations.nodes("properties").into_iter().map(key_name).collect();
    }
    None
}

fn crowded(relation: &Relation, loaded: &[String]) -> bool {
    let Some(shape) = &relation.shape else { return true };
    if !shape.many {
        return false;
    }
    let other_many = loaded
        .iter()
        .any(|name| name.contains('.') || shape.siblings.get(name) != Some(&false));
    shape.eager_many || other_many
}

fn array_plan(context: &Context, relations: Node, name: &str) -> Option<Edit> {
    let Some(last) = relations.list("elements").last().copied().flatten() else {
        let text = format!("['{name}']");
        return (!has_comment_in(context, relations.start(), relations.end()))
            .then(|| Edit::replace(relations.start(), relations.end(), text));
    };
    let quote = text_of(context, last).chars().next().unwrap_or('\'');
    Some(Edit::insert(last.end(), format!(", {quote}{name}{quote}")))
}

fn relations_plan(context: &Context, relations: Node, name: &str) -> Option<Edit> {
    if relations.is("ArrayExpression") {
        return array_plan(context, relations, name);
    }
    is_plain_object(Some(relations))
        .then(|| adding_property(context, relations, &format!("{name}: true")))
        .flatten()
}

fn relations_property(options: Node) -> Option<Node> {
    options
        .nodes("properties")
        .into_iter()
        .find(|property| key_name(*property).as_deref() == Some(RELATIONS))
}

fn options_plan(context: &Context, options: Node, name: &str) -> Option<Edit> {
    let keys: Option<Vec<String>> = options.nodes("properties").into_iter().map(key_name).collect();
    if keys?.iter().any(|key| BLOCKING_KEYS.contains(&key.as_str())) {
        return None;
    }
    match relations_property(options) {
        None => adding_property(context, options, &format!("{RELATIONS}: ['{name}']")),
        Some(property) => relations_plan(context, property.node("value")?, name),
    }
}

fn relation_edit(context: &Context, query: &QueryOrigin, relation: &Relation) -> Option<Edit> {
    let name = relation.relation.as_str();
    let arguments = query.call.list("arguments");
    if !FINDERS.contains(&query.method.as_str()) || !IDENTIFIER.is_match(name) || arguments.len() > query.options + 1 {
        return None;
    }
    if arguments
        .iter()
        .any(|argument| argument.is_none_or(|argument| argument.is("SpreadElement")))
    {
        return None;
    }
    let Some(options) = arguments.get(query.options).copied().flatten() else {
        let fits = arguments.len() == query.options && !crowded(relation, &[]);
        return fits
            .then(|| appending_argument(context, query.call, &format!("{{ {RELATIONS}: ['{name}'] }}")))
            .flatten();
    };
    if !is_plain_object(Some(options)) {
        return None;
    }
    let loaded = loaded_names(relations_property(options).and_then(|property| property.node("value")))?;
    if crowded(relation, &loaded) {
        return None;
    }
    options_plan(context, options, name)
}

/// The `addRelation` suggestion, with the report's `data` the plugin passes along (its text values only).
pub fn add_relation(context: &Context, query: &QueryOrigin, relation: &Relation, data: &[(&str, &str)]) -> Fixes {
    let Some(edit) = relation_edit(context, query, relation) else {
        return Fixes::default();
    };
    let data = data
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    Fixes {
        fix: Vec::new(),
        suggest: vec![Suggestion {
            message_id: "addRelation".into(),
            data: Some(data),
            edits: vec![edit],
        }],
    }
}
