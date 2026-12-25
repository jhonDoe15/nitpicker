//! The calls of `handleCallExpression` and `handleNewExpression` in `typescript/visitors/calls.ts` that make the file they
//! name an entry, and the glob imports. This port does not follow them, so a file with one goes back to knip.
use oxc_ast::ast::{Argument, CallExpression, Expression, NewExpression};

/// `require.resolve(..)`, `import.meta.resolve(..)`, `require.context(..)` or `import.meta.glob(..)`.
pub(in crate::typescript::knip) fn is_call_of_file(call: &CallExpression) -> bool {
    let Expression::StaticMemberExpression(member) = call.callee.without_parentheses() else {
        return false;
    };
    let is_owner = match member.object.without_parentheses() {
        Expression::Identifier(object) => object.name == "require",
        Expression::ImportMeta(_) | Expression::NewTarget(_) => true,
        _ => false,
    };
    is_owner
        && matches!(
            member.property.name.as_str(),
            "resolve" | "context" | "glob" | "globEager"
        )
}

/// `new URL(.., import.meta.url)`, or `new Worker(..)` of a call in a file with the text of the `worker_threads` module.
pub(in crate::typescript::knip) fn is_new_of_file(new: &NewExpression, text: &str) -> bool {
    let Expression::Identifier(callee) = new.callee.without_parentheses() else {
        return false;
    };
    match callee.name.as_str() {
        "URL" => new.arguments.get(1).is_some_and(is_meta_member),
        "Worker" => {
            text.contains("worker_threads") && matches!(new.arguments.first(), Some(Argument::CallExpression(_)))
        }
        _ => false,
    }
}

fn is_meta_member(argument: &Argument) -> bool {
    let Argument::StaticMemberExpression(member) = argument else {
        return false;
    };
    matches!(member.object, Expression::ImportMeta(_) | Expression::NewTarget(_))
}
