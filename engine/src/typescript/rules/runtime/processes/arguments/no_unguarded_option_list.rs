//! `no-unguarded-option-list`: an option built from a list that can be empty. Ported from
//! `no-unguarded-option-list.mts`.
use super::list_sources::{joined_list, resolved_value};
use super::possibly_empty::possibly_empty_list;
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::callees::callee_method;
use crate::typescript::rules::runtime::processes::calls::option_lookup::property_key_name;
use crate::typescript::rules::runtime::processes::calls::tracked::{Tracking, tracked};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::{Node, Value};

const RULE: &str = "no-unguarded-option-list";
const FILE_FORMS: [&str; 8] = [
    "spawn",
    "spawnSync",
    "execFile",
    "execFileSync",
    "fork",
    "execa",
    "execaSync",
    "execaNode",
];
const CONFIG_KEYS: [&str; 6] = [
    "rules",
    "languageOptions",
    "plugins",
    "settings",
    "linterOptions",
    "processor",
];
const EMPTY_OPTION_VALUE: &str = "This option takes its value from a list that a filter or a listing in this function can leave empty, and nothing checks its length. With an empty list the tool gets an empty value (--dir '') or takes the next flag as the value, and most tools then fall back to their default (the working directory, every file) or reject the run. Check the list first and skip the option, or the run, when it is empty.";
const EMPTY_FILES: &str = "This configuration block takes files from a list that a filter or a listing in this function can leave empty, and nothing checks its length. ESLint rejects a block with an empty files array, and the whole configuration fails to load. Leave the block out when the list is empty.";

/// `/^-{1,2}[A-Za-z][\w-]*$/u`.
fn is_flag_text(text: &str) -> bool {
    let rest = text.trim_start_matches('-');
    let dashes = text.len() - rest.len();
    let mut characters = rest.chars();
    (1..=2).contains(&dashes)
        && characters.next().is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
}

fn is_flag(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("Literal")
            && matches!(node.get("value"), Value::Text(..))
            && node.text("value").is_some_and(|text| is_flag_text(&text))
    })
}

fn list_of(node: Node) -> Option<Node> {
    if node.is("SpreadElement") {
        None
    } else {
        joined_list(node).map(|(list, _)| list)
    }
}

fn option_values<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Vec<Node<'v>> {
    let list = resolved_value(env, call.list("arguments").get(1).copied().flatten());
    let Some(list) = list.filter(|list| list.is("ArrayExpression")) else {
        return Vec::new();
    };
    let elements = list.list("elements");
    let mut found = Vec::new();
    for (index, element) in elements.iter().enumerate() {
        let Some(Some(value)) = elements.get(index + 1) else {
            continue;
        };
        if is_flag(*element) && list_of(*value).is_some_and(|items| possibly_empty_list(env, items)) {
            found.push(*value);
        }
    }
    found
}

fn is_pushed(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    let pushes = parent.is("CallExpression")
        && parent.nodes("arguments").contains(&node)
        && parent
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(|callee| name_of(callee.node("property")))
            .is_some_and(|name| matches!(name.as_str(), "push" | "unshift"));
    pushes || parent.is("ArrayExpression")
}

fn empty_files<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> Option<Node<'v>> {
    let properties: Vec<Node> = node
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("Property"))
        .collect();
    let files = properties
        .iter()
        .find(|property| property_key_name(**property).as_deref() == Some("files"))?;
    let is_config = properties
        .iter()
        .any(|property| property_key_name(*property).is_some_and(|name| CONFIG_KEYS.contains(&name.as_str())));
    let value = files.node("value")?;
    (is_config && is_pushed(node) && possibly_empty_list(env, value)).then_some(value)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    tracked(view.program(), Tracking::Plain, |node, bindings| {
        if node.is("CallExpression") {
            let method = node.node("callee").and_then(|callee| callee_method(callee, bindings));
            if method.is_some_and(|method| FILE_FORMS.contains(&method.as_str())) {
                found.extend(
                    option_values(env, node)
                        .into_iter()
                        .map(|value| (value, EMPTY_OPTION_VALUE)),
                );
            }
        } else if node.is("ObjectExpression")
            && let Some(files) = empty_files(env, node)
        {
            found.push((files, EMPTY_FILES));
        }
    });
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message.to_string());
    }
}
