//! State and query hooks, which give what they hold the type they are called with.
use super::{around, found, under};
use crate::typescript::lossy_json::project::{File, Top, declared};
use crate::typescript::lossy_json::reads::raw::Raw;
use crate::typescript::lossy_json::reads::{Read, Start};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, ObjectPropertyKind, PropertyKey};
use oxc_semantic::NodeId;

const HOOKS: [&str; 4] = ["useSWR", "useQuery", "useSuspenseQuery", "useSWRImmutable"];

pub(super) fn is_hook(name: &str) -> bool {
    HOOKS.contains(&name)
}

/// `useState<T>(() => JSON.parse(text))`.
pub(super) fn state<'b>(file: &File<'b>, id: NodeId, call: &'b CallExpression<'b>) -> Option<Read<'b>> {
    let written = call.type_arguments.as_ref()?.params.first()?;
    let given = call.arguments.first()?.as_expression()?;
    let raw = file.raw(given, 0).or_else(|| file.raw_step(given, 0))?;
    let start = match file.nodes.above(id).1 {
        AstKind::VariableDeclarator(declarator) => match &declarator.id {
            BindingPattern::ArrayPattern(pattern) => match pattern.elements.first().and_then(Option::as_ref) {
                Some(value) => Start::Pattern(value),
                None => Start::Nowhere,
            },
            _ => Start::Node(id),
        },
        _ => Start::Node(id),
    };
    found(id, call.span, file.given(written)?, raw, start)
}

/// What the queried function of a hook resolves to, when it is read from JSON and nothing converts it on the way.
fn fetched<'b>(file: &File<'b>, given: &'b Expression<'b>) -> Option<Raw> {
    match given.get_inner_expression() {
        Expression::Identifier(name) => {
            let step = declared(file, &name.name, &mut |file, found| match found {
                Top::Function(function) => {
                    let values = file.returns(function.span);
                    values
                        .into_iter()
                        .find_map(|value| file.raw(value, 1).filter(|_| function.return_type.is_none()))
                }
                other => other.value().and_then(|value| file.raw_step(value, 1)),
            });
            step.flatten()
        }
        _ => file.raw_step(given, 0),
    }
}

pub(super) fn hook<'b>(file: &File<'b>, id: NodeId, call: &'b CallExpression<'b>, name: &str) -> Option<Read<'b>> {
    let written = call.type_arguments.as_ref()?.params.first()?;
    let raw = if name.starts_with("useSWR") {
        fetched(file, call.arguments.get(1)?.as_expression()?)?
    } else {
        let Some(Argument::ObjectExpression(options)) = call.arguments.first() else {
            return None;
        };
        let option = |wanted: &str| {
            options.properties.iter().find_map(|each| match each {
                ObjectPropertyKind::ObjectProperty(property) => {
                    matches!(&property.key, PropertyKey::StaticIdentifier(key) if key.name == wanted)
                        .then_some(&property.value)
                }
                ObjectPropertyKind::SpreadProperty(_) => None,
            })
        };
        if option("select").is_some() {
            return None;
        }
        fetched(file, option("queryFn")?)?
    };
    let (shown, lost) = file.given(written)?;
    around(
        found(id, call.span, (shown, under("data", lost)), raw, Start::Node(id)),
        1,
    )
}
