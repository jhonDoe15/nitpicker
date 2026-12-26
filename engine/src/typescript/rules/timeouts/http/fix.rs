//! `httpTimeoutFix`: a deadline added to the call's options, `signal` for fetch and `timeout` for axios methods.
use super::clients::{AXIOS, Found, axios_position};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::{adding_property, appending_argument, is_plain_object, key_name};
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::view::Node;

const TIMEOUT_MS: &str = "10000";
const DEADLINE_KEYS: [&str; 4] = ["signal", "timeout", "dispatcher", "agent"];

fn with_deadline(context: &Context, call: Node, index: usize, property: &str) -> Option<Edit> {
    let arguments = call.list("arguments");
    let Some(options) = arguments.get(index).copied().flatten() else {
        return if arguments.len() == index {
            appending_argument(context, call, &format!("{{ {property} }}"))
        } else {
            None
        };
    };
    if !is_plain_object(Some(options)) {
        return None;
    }
    let has_deadline = options
        .nodes("properties")
        .into_iter()
        .any(|entry| key_name(entry).is_some_and(|key| DEADLINE_KEYS.contains(&key.as_str())));
    if has_deadline {
        None
    } else {
        adding_property(context, options, property)
    }
}

fn http_timeout_fix(context: &Context, call: Node, found: &Found) -> Option<Edit> {
    if call
        .nodes("arguments")
        .into_iter()
        .any(|argument| argument.is("SpreadElement"))
    {
        return None;
    }
    let callee = call.node("callee")?;
    if found.client == "fetch" {
        let property = format!("signal: AbortSignal.timeout({TIMEOUT_MS})");
        return (callee.is("Identifier") || callee.is("MemberExpression"))
            .then(|| with_deadline(context, call, 1, &property))
            .flatten();
    }
    let method_call = found.client == AXIOS
        && found.call.starts_with("axios.")
        && found.call != "axios.create()"
        && callee.is("MemberExpression")
        && !callee.flag("computed");
    let method = callee.node("property").and_then(|property| property.name());
    let index = if method_call {
        axios_position(method.as_deref())?
    } else {
        return None;
    };
    with_deadline(context, call, index, &format!("timeout: {TIMEOUT_MS}"))
}

/// The `addTimeout` suggestion, when the call takes one.
pub fn timeout_suggestion(context: &Context, call: Node, found: &Found) -> Fixes {
    let edit = http_timeout_fix(context, call, found);
    let suggest = edit.map(|edit| Suggestion {
        message_id: "addTimeout".into(),
        data: Some(vec![("ms".into(), TIMEOUT_MS.into())]),
        edits: vec![edit],
    });
    Fixes {
        fix: Vec::new(),
        suggest: suggest.into_iter().collect(),
    }
}
