//! `raisedTimeoutFix`: the suggestion that drops a raised timeout, from an inline options object or the last argument.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, removing_property};
use crate::typescript::rules::support::view::Node;

/// `removingLastArgument`.
fn removing_last_argument(context: &Context, call: Node, argument: Node) -> Option<Edit> {
    let arguments = call.nodes("arguments");
    if arguments.last() != Some(&argument) {
        return None;
    }
    let position = arguments.iter().position(|each| *each == argument)?;
    let start = if position == 0 {
        argument.start()
    } else {
        arguments[position - 1].end()
    };
    (!has_comment_in(context, start, argument.end())).then(|| Edit::remove(start, argument.end()))
}

pub fn raised_timeout_fix(context: &Context, timeout: Node) -> Option<Edit> {
    let parent = timeout.parent()?;
    if parent.is("Property") && parent.node("value") == Some(timeout) && !parent.flag("computed") {
        let options = parent.parent()?;
        let inline = options.is("ObjectExpression")
            && options
                .parent()
                .is_some_and(|call| call.is("CallExpression") && call.nodes("arguments").contains(&options));
        return if inline {
            removing_property(context, parent)
        } else {
            None
        };
    }
    let is_argument = parent.is("CallExpression")
        && parent
            .nodes("arguments")
            .iter()
            .position(|each| *each == timeout)
            .is_some_and(|at| at > 0);
    if is_argument {
        removing_last_argument(context, parent, timeout)
    } else {
        None
    }
}
