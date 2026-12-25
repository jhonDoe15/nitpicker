//! Decorators, and the pipes they are given.
use crate::typescript::ParsedFile;
use crate::typescript::nest::names::Links;
use oxc_ast::ast::{Argument, Expression};
use oxc_span::GetSpan;

/// What checks a value before the handler gets it, from the least to the most that can happen to it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pipe {
    None,
    /// NestJS's own `ValidationPipe`.
    Nest,
    /// A pipe that may check the value in a way of its own.
    Other,
}

pub struct Decorator {
    /// The package or file the decorator is imported from.
    pub source: Option<String>,
    pub name: String,
    /// The name it has in this file.
    pub local: String,
    pub pipe: Pipe,
}

fn is_nest_pipe(links: &Links, name: &str) -> bool {
    links
        .imports
        .get(name)
        .is_some_and(|found| found.source == "@nestjs/common" && found.name == "ValidationPipe")
}

fn pipe(parsed: &ParsedFile, links: &Links, argument: &Argument) -> Pipe {
    let nest = |callee: &Expression| matches!(callee, Expression::Identifier(name) if is_nest_pipe(links, &name.name));
    match argument.as_expression() {
        Some(
            Expression::StringLiteral(_) | Expression::ObjectExpression(_) | Expression::ArrowFunctionExpression(_),
        ) => Pipe::None,
        Some(Expression::NewExpression(made)) if nest(&made.callee) => {
            let span = made.span();
            match parsed.slice(span.start, span.end).contains("expectedType") {
                true => Pipe::Other,
                false => Pipe::Nest,
            }
        }
        Some(given) if nest(given) => Pipe::Nest,
        _ => Pipe::Other,
    }
}

fn mark(parsed: &ParsedFile, links: &Links, decorator: &oxc_ast::ast::Decorator) -> Decorator {
    let (callee, arguments) = match &decorator.expression {
        Expression::CallExpression(call) => (&call.callee, call.arguments.as_slice()),
        other => (other, [].as_slice()),
    };
    let (local, member) = match callee {
        Expression::Identifier(name) => (name.name.as_str(), None),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(name) => (name.name.as_str(), Some(member.property.name.as_str())),
            _ => ("", None),
        },
        _ => ("", None),
    };
    let imported = links.imports.get(local);
    let name = member.or(imported.map(|found| found.name.as_str())).unwrap_or(local);
    Decorator {
        source: imported.map(|found| found.source.clone()),
        name: name.to_string(),
        local: local.to_string(),
        pipe: arguments
            .iter()
            .map(|argument| pipe(parsed, links, argument))
            .max()
            .unwrap_or(Pipe::None),
    }
}

pub fn marks(parsed: &ParsedFile, links: &Links, list: &[oxc_ast::ast::Decorator]) -> Vec<Decorator> {
    list.iter().map(|decorator| mark(parsed, links, decorator)).collect()
}

/// The pipe that `@UsePipes` puts on a controller or a handler.
pub fn used_pipe(marks: &[Decorator]) -> Pipe {
    marks
        .iter()
        .filter(|mark| mark.name == "UsePipes")
        .map(|mark| mark.pipe)
        .max()
        .unwrap_or(Pipe::None)
}
