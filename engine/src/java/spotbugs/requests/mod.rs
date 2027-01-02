//! SpotBugs' `CrossSiteScripting` and `FindSqlInjection`, as measured on test code: both follow what the values of
//! one body are in the order of its code. `walk` takes the statements and `request` and `sql` say what each
//! expression leaves behind.
mod request;
mod run;
mod sinks;
mod sql;
mod walk;

use super::Context;
use super::idioms::{Compiled, compiled};
use crate::engine::source::named_children;
use tree_sitter::Node;

pub use run::Handed;
use run::Method;

pub fn requests<'a>(context: &Context<'a>, declared: &[Node<'a>], handed: &Handed) {
    let request = context.wants(sinks::PATTERNS) && sinks::MARKS.iter().any(|mark| context.file.text.contains(mark));
    let sql = context.wants(sql::PATTERNS) && sql::MARKS.iter().any(|mark| context.file.text.contains(mark));
    if !request && !sql {
        return;
    }
    let classes: Vec<(String, Vec<Compiled>)> = declared
        .iter()
        .filter_map(|class| {
            let own = context.resolver.scope.names.get(&class.id())?.clone();
            let methods = compiled(context, &own, *class);
            Some((own, methods))
        })
        .collect();
    if request {
        let mut fields = request::Fields::new();
        for quiet in [true, false] {
            for (own, methods) in &classes {
                request::check(context, own, methods, (&mut fields, &handed.files), quiet);
            }
        }
    }
    if sql {
        for (own, methods) in &classes {
            sql::check(context, own, methods, &handed.sql);
        }
    }
}

/// The names of the parameters of a method or constructor, in order; a compact constructor has its record's.
fn parameters(context: &Context, member: Node) -> Vec<String> {
    let listed = match member.kind() {
        "method_declaration" | "constructor_declaration" => member.child_by_field_name("parameters"),
        "compact_constructor_declaration" => member
            .parent()
            .and_then(|body| body.parent())
            .and_then(|record| record.child_by_field_name("parameters")),
        _ => None,
    };
    listed
        .map_or_else(Vec::new, named_children)
        .into_iter()
        .filter_map(super::expose::parameter_name)
        .map(|name| context.text(name).to_string())
        .collect()
}

/// How calls elsewhere name the method; a lambda has no name.
fn method(context: &Context, own: &str, member: Node, arity: usize) -> Option<Method> {
    let name = match member.kind() {
        "method_declaration" => context.text(member.child_by_field_name("name")?).to_string(),
        "constructor_declaration" | "compact_constructor_declaration" => "<init>".to_string(),
        _ => return None,
    };
    Some(Method {
        class: own.to_string(),
        name,
        arity,
    })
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
