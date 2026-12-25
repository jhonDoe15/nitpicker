//! Code next to a JSON read that turns its members into what their types say.
use super::reads::{Reads, argument_text, callee};
use super::types::Lost;
use crate::typescript::row_fetches::find::{Body, function_named};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, AssignmentTarget, BindingPattern, CallExpression, Expression, PropertyKey};
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

/// Words of functions that turn a parsed value into the declared one.
const REVIVES: [&str; 21] = [
    "revive",
    "reviver",
    "hydrate",
    "rehydrate",
    "deserialize",
    "deserialise",
    "convert",
    "normalize",
    "normalise",
    "transform",
    "restore",
    "coerce",
    "migrate",
    "decode",
    "parse",
    "unserialize",
    "cast",
    "instance",
    "from",
    "dates",
    "validate",
];
/// Last words of functions that parse something smaller or do something else.
const OTHERS: [&str; 6] = ["int", "float", "uri", "component", "entries", "async"];
const DATES: [&str; 7] = ["date", "iso", "dayjs", "moment", "luxon", "time", "timestamp"];
const MADE: [&str; 3] = ["new Date(", "new Map(", "new Set("];

fn mentions(text: &str, name: &str) -> bool {
    let part = |letter: char| letter.is_alphanumeric() || letter == '_' || letter == '$';
    text.match_indices(name)
        .any(|(at, _)| !text[..at].ends_with(part) && !text[at + name.len()..].starts_with(part))
}

fn converts(text: &str) -> bool {
    MADE.iter().any(|made| {
        text.match_indices(made)
            .any(|(at, _)| !text[at + made.len()..].starts_with(')'))
    })
}

fn is_named_so(call: &CallExpression, words: &[String]) -> bool {
    let on = matches!(callee(call), Some((_, Some(Expression::Identifier(owner))))
        if matches!(owner.name.as_str(), "Date" | "Array" | "Object" | "Buffer"));
    let other = words.last().is_some_and(|last| OTHERS.contains(&last.as_str()));
    !on && !other && words.iter().any(|word| REVIVES.contains(&word.as_str()))
}

impl<'b> Reads<'_, 'b> {
    /// Something in the region has a name that says it turns values into what they were, or a function of the project
    /// that the region uses makes dates, maps or sets.
    pub fn is_revived(&self, region: Span) -> bool {
        self.calls(region).any(|(call, words)| is_named_so(call, &words)) || self.is_made_elsewhere(region)
    }

    fn is_made_elsewhere(&self, region: Span) -> bool {
        let mut seen = HashSet::new();
        self.nodes.within(region).any(|(_, kind)| match kind {
            AstKind::CallExpression(call) => {
                let own = match callee(call) {
                    Some((name, Some(Expression::ThisExpression(_)))) => self.is_method_that_converts(name),
                    _ => false,
                };
                own || self.function_converts(&call.callee, &mut seen)
                    || call
                        .arguments
                        .iter()
                        .filter_map(Argument::as_expression)
                        .any(|given| self.function_converts(given, &mut seen))
            }
            AstKind::NewExpression(made) => made.arguments.iter().filter_map(Argument::as_expression).any(|given| {
                let own = !matches!(&made.callee, Expression::Identifier(name) if self.nodes.symbol(name).is_none());
                own && self.json(given, 0)
            }),
            AstKind::AssignmentExpression(assignment) => {
                matches!(assignment.left, AssignmentTarget::ComputedMemberExpression(_))
                    && converts(self.nodes.text(assignment.right.span()))
            }
            _ => false,
        })
    }

    fn is_method_that_converts(&self, name: &str) -> bool {
        self.nodes.within(self.module.program.span).any(|(_, kind)| {
            let (key, span) = match kind {
                AstKind::MethodDefinition(method) => (&method.key, method.span),
                AstKind::PropertyDefinition(property) => (&property.key, property.span),
                _ => return false,
            };
            matches!(key, PropertyKey::StaticIdentifier(key) if key.name == name) && converts(self.nodes.text(span))
        })
    }

    /// The name of a function outside the region whose body makes a date, map or set of something.
    fn function_converts(&self, named: &Expression<'b>, seen: &mut HashSet<&'b str>) -> bool {
        let Expression::Identifier(name) = named.get_inner_expression() else {
            return false;
        };
        if self.nodes.symbol(name).is_none() || !seen.insert(name.name.as_str()) {
            return false;
        }
        let mut found = false;
        function_named(self.module, &name.name, &mut |module, callable| {
            let span = match callable.body {
                Body::Block(body) => body.span,
                Body::Expression(body) => body.span(),
            };
            found |= converts(span.source_text(module.text));
        });
        found
    }

    /// Other names that the region gives the member as it takes the value apart.
    fn names(&self, region: Span, name: &str) -> Vec<&'b str> {
        let taken = self.nodes.within(region).filter_map(|(_, kind)| match kind {
            AstKind::BindingProperty(property) => match (&property.key, &property.value) {
                (PropertyKey::StaticIdentifier(key), BindingPattern::BindingIdentifier(own)) if key.name == name => {
                    Some(own.name.as_str())
                }
                _ => None,
            },
            _ => None,
        });
        taken.collect()
    }

    /// The region writes the member again, or makes a date, map or set of it.
    pub fn is_converted(&self, region: Span, lost: &Lost) -> bool {
        let Some(name) = lost.path.last() else {
            return converts(self.nodes.text(region));
        };
        let mut names = self.names(region, name);
        names.push(name);
        let told = |text: &str| names.iter().any(|name| mentions(text, name));
        let called = self.calls(region).any(|(call, words)| {
            let kind = words.last().is_some_and(|last| matches!(last.as_str(), "map" | "set")) && words.len() > 1;
            (kind || words.iter().any(|word| DATES.contains(&word.as_str())))
                && argument_text(self.module, &call.arguments).into_iter().any(told)
        });
        called || self.nodes.within(region).any(|(_, kind)| match kind {
            AstKind::ObjectProperty(property) => {
                let made = !property.shorthand
                    || matches!(&property.value, Expression::Identifier(own) if self.nodes.initializer(own).is_some());
                made && matches!(&property.key, PropertyKey::StaticIdentifier(key) if key.name.as_str() == name)
            }
            AstKind::AssignmentExpression(assignment) => {
                matches!(&assignment.left, AssignmentTarget::StaticMemberExpression(member)
                        if member.property.name.as_str() == name)
            }
            AstKind::NewExpression(made) => {
                let text = self.nodes.text(made.span);
                MADE.iter().any(|known| text.starts_with(known)) && told(text)
            }
            _ => false,
        })
    }
}
