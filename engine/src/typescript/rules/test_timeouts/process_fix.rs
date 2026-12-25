//! `processTimeoutFix`: the suggestion that adds a timeout to a synchronous subprocess call.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{adding_property, appending_argument, is_plain_object, key_name};
use crate::typescript::rules::support::view::Node;

fn added_to_options(context: &Context, options: Node, timeout: u64) -> Option<Edit> {
    if !is_plain_object(Some(options))
        || options
            .nodes("properties")
            .into_iter()
            .any(|entry| key_name(entry).as_deref() == Some("timeout"))
    {
        return None;
    }
    adding_property(context, options, &format!("timeout: {timeout}"))
}

fn missing_options(context: &Context, call: Node, method: &str, timeout: u64) -> Option<Edit> {
    let options = format!("{{ timeout: {timeout} }}");
    let arguments = call.nodes("arguments");
    if method == "execSync" {
        return if arguments.len() == 1 {
            appending_argument(context, call, &options)
        } else {
            None
        };
    }
    match arguments.len() {
        1 => appending_argument(context, call, &format!("[], {options}")),
        2 if arguments[1].is("ArrayExpression") => appending_argument(context, call, &options),
        _ => None,
    }
}

pub fn process_timeout_fix(
    context: &Context,
    call: Node,
    method: &str,
    timeout: u64,
    options: Option<Node>,
) -> Option<Edit> {
    let arguments = call.nodes("arguments");
    if arguments.is_empty() || arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return None;
    }
    match options {
        None => missing_options(context, call, method, timeout),
        Some(options) => added_to_options(context, options, timeout),
    }
}
