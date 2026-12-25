//! `retryFix` of `test-retry-fix.mts`: the retry option dropped from the call that sets it, or the statement that
//! only sets it.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{removing_property, removing_statement};
use crate::typescript::rules::support::view::Node;

fn is_options_of_call(object: Node) -> bool {
    object
        .parent()
        .is_some_and(|parent| parent.is("CallExpression") && parent.nodes("arguments").contains(&object))
}

pub fn retry_fix(context: &Context, retry: Node) -> Option<Edit> {
    let parent = retry.parent()?;
    if parent.is("Property") && parent.node("value") == Some(retry) && !parent.flag("computed") {
        let object = parent.parent().filter(|object| object.is("ObjectExpression"))?;
        return if is_options_of_call(object) {
            removing_property(context, parent)
        } else {
            None
        };
    }
    let statement = parent.parent().filter(|statement| statement.is("ExpressionStatement"));
    if parent.is("CallExpression") && parent.list("arguments").len() == 1 {
        return removing_statement(context, statement?);
    }
    None
}
