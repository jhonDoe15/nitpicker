//! SpotBugs' `CrossSiteScripting` and `FindSqlInjection`, as measured on test code: both follow what the values of
//! one body are in the order of its code. `walk` takes the statements and `request` and `sql` say what each
//! expression leaves behind.
mod request;
mod sinks;
mod sql;
mod walk;

use super::Context;
use super::idioms::{Compiled, compiled};
use tree_sitter::Node;

pub use sql::Passed;

pub fn requests<'a>(context: &Context<'a>, declared: &[Node<'a>], passed: &Passed) {
    let request = context.wants(sinks::PATTERNS) && sinks::MARKS.iter().any(|mark| context.file.text.contains(mark));
    let sql = context.wants(sql::PATTERNS) && sql::MARKS.iter().any(|mark| context.file.text.contains(mark));
    if !request && !sql {
        return;
    }
    for class in declared.iter().copied() {
        let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
            continue;
        };
        let methods = compiled(context, &own, class);
        if request {
            request::check(context, &own, &methods);
        }
        if sql {
            sql::check(context, &own, &methods, passed);
        }
    }
}

/// The code of a method, constructor or lambda; initializers have no parameter to read a request from.
fn body<'a>(method: &Compiled<'a>) -> Option<Node<'a>> {
    matches!(
        method.member.kind(),
        "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" | "lambda_expression"
    )
    .then(|| method.member.child_by_field_name("body"))
    .flatten()
}
