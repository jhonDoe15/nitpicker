pub mod uploads;

use crate::typescript::ParsedFile;
use crate::typescript::ignored_falsy::field::Lazy;
use crate::typescript::ignored_falsy::field::built;
use crate::typescript::ignored_falsy::field::shapes::{Shape, key_name};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, BindingPattern, Expression, FormalParameter, IdentifierReference, TSType};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const DEPTH: usize = 6;

#[derive(Clone, Copy, PartialEq)]
pub enum Sent {
    Body,
    Address,
    Form,
    Argument,
}

#[derive(Clone)]
pub struct Origin {
    pub sent: Sent,
    pub shape: Option<Shape>,
}

pub struct Origins<'n, 'b> {
    nodes: &'n Nodes<'b>,
    forms: bool,
    server: bool,
    uploads: Vec<Span>,
}

pub fn path<'b>(expression: &'b Expression<'b>) -> Option<(&'b IdentifierReference<'b>, Vec<&'b str>)> {
    match expression.get_inner_expression() {
        Expression::Identifier(name) => Some((name, Vec::new())),
        Expression::StaticMemberExpression(member) => {
            let (root, mut steps) = path(&member.object)?;
            steps.push(member.property.name.as_str());
            Some((root, steps))
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            oxc_ast::ast::ChainElement::StaticMemberExpression(member) => {
                let (root, mut steps) = path(&member.object)?;
                steps.push(member.property.name.as_str());
                Some((root, steps))
            }
            _ => None,
        },
        _ => None,
    }
}

fn request_part(steps: &[&str]) -> Option<(Sent, usize)> {
    match steps {
        ["body", ..] => Some((Sent::Body, 1)),
        ["query" | "params", ..] => Some((Sent::Address, 1)),
        ["request", "body", ..] => Some((Sent::Body, 2)),
        ["request", "query", ..] => Some((Sent::Address, 2)),
        _ => None,
    }
}

fn is_request(receiver: &Expression) -> bool {
    path(receiver).is_some_and(|(root, steps)| {
        std::iter::once(root.name.as_str())
            .chain(steps)
            .any(|step| matches!(step, "req" | "request"))
    })
}

fn read_by_name(receiver: &Expression) -> Option<Origin> {
    let (root, steps) = path(receiver)?;
    let name = steps.last().copied().unwrap_or(root.name.as_str()).to_ascii_lowercase();
    let sent = if name.contains("form") {
        Sent::Form
    } else if name.contains("params") || name.contains("query") {
        Sent::Address
    } else {
        return None;
    };
    Some(Origin { sent, shape: None })
}

impl<'n, 'b> Origins<'n, 'b> {
    pub fn of(nodes: &'n Nodes<'b>, parsed: &ParsedFile, handlers: &HashSet<PathBuf>) -> Origins<'n, 'b> {
        let text = parsed.text;
        let only_forms = text.contains(".urlencoded(") && !text.contains(".json(") && !text.contains("bodyParser.json");
        let forms = only_forms || text.contains("formidable(") || handlers.contains(Path::new(parsed.path));
        let server = parsed
            .program
            .directives
            .iter()
            .any(|directive| directive.directive == "use server");
        Origins {
            nodes,
            forms,
            server,
            uploads: uploads::spans(nodes),
        }
    }

    pub fn of_value(&self, fields: &Lazy, value: &'b Expression<'b>) -> Option<Origin> {
        let (root, steps) = path(value)?;
        if std::iter::once(root.name.as_str())
            .chain(steps.iter().copied())
            .any(|step| step == "session")
        {
            return None;
        }
        let mut origin = self.of_name(fields, root, &steps, 0)?;
        if origin.sent == Sent::Body && self.in_upload(value.span().start) {
            origin.sent = Sent::Form;
        }
        Some(origin)
    }

    fn body(&self) -> Sent {
        if self.forms { Sent::Form } else { Sent::Body }
    }

    fn in_upload(&self, at: u32) -> bool {
        self.uploads.iter().any(|span| span.start <= at && at < span.end)
    }

    fn of_name(&self, fields: &Lazy, name: &IdentifierReference<'b>, steps: &[&str], depth: usize) -> Option<Origin> {
        let symbol = self.nodes.symbol(name)?;
        if let Some((sent, skip)) = request_part(steps)
            && matches!(name.name.as_str(), "req" | "request" | "ctx")
            && self.parameter(symbol).is_some()
        {
            let sent = if sent == Sent::Body { self.body() } else { sent };
            return (steps.len() > skip).then_some(Origin { sent, shape: None });
        }
        if let Some((function, parameter)) = self.parameter(symbol) {
            return self.of_parameter(fields, function, parameter);
        }
        let declarator = self.nodes.declarator(symbol)?;
        let init = declarator.init.as_ref()?;
        let mut origin = self.of_source(fields, init, steps, depth + 1)?;
        if let Expression::TSAsExpression(cast) = init.without_parentheses()
            && let TSType::TSTypeLiteral(literal) = &cast.type_annotation
        {
            origin.shape = Some(fields.shapes.members(&literal.members));
        }
        Some(origin)
    }

    fn of_source(&self, fields: &Lazy, source: &'b Expression<'b>, steps: &[&str], depth: usize) -> Option<Origin> {
        if depth > DEPTH {
            return None;
        }
        match source.get_inner_expression() {
            Expression::AwaitExpression(found) => self.of_source(fields, &found.argument, steps, depth + 1),
            Expression::CallExpression(call) => {
                let Expression::StaticMemberExpression(member) = &call.callee else {
                    return None;
                };
                let first = call.arguments.first().and_then(Argument::as_expression);
                match member.property.name.as_str() {
                    "json" if call.arguments.is_empty() && is_request(&member.object) => Some(Origin {
                        sent: self.body(),
                        shape: None,
                    }),
                    "parse" | "safeParse" | "parseAsync" => {
                        let mut origin = self.of_source(fields, first?, &[], depth + 1)?;
                        if self.nodes.text(member.object.span()).starts_with("formidable") {
                            origin.sent = Sent::Form;
                        }
                        if let Expression::Identifier(schema) = &member.object {
                            origin.shape = fields.shape(&schema.name);
                        }
                        Some(origin)
                    }
                    "get" if matches!(first, Some(Expression::StringLiteral(_))) => read_by_name(&member.object),
                    _ => None,
                }
            }
            other => {
                let (root, mut all) = path(other)?;
                all.extend_from_slice(steps);
                if let Some((sent, _)) = request_part(&all)
                    && matches!(root.name.as_str(), "req" | "request" | "ctx")
                {
                    let sent = if sent == Sent::Body { self.body() } else { sent };
                    return Some(Origin { sent, shape: None });
                }
                self.of_name(fields, root, &all, depth + 1)
            }
        }
    }

    fn parameter(&self, symbol: SymbolId) -> Option<(NodeId, &'b FormalParameter<'b>)> {
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let found = std::iter::once(declared)
            .chain(self.nodes.semantic.nodes().ancestor_ids(declared))
            .find_map(|id| match self.nodes.semantic.nodes().kind(id) {
                AstKind::FormalParameter(parameter) => Some(Some((id, parameter))),
                AstKind::VariableDeclarator(_) | AstKind::Function(_) => Some(None),
                _ => None,
            })??;
        Some((self.nodes.function(found.0)?, found.1))
    }

    fn annotated(fields: &Lazy, parameter: &FormalParameter) -> Option<Shape> {
        match &parameter.type_annotation.as_ref()?.type_annotation {
            TSType::TSTypeLiteral(literal) => Some(fields.shapes.members(&literal.members)),
            other => fields.shape(built::referred(other)?),
        }
    }

    fn of_parameter(&self, fields: &Lazy, function: NodeId, parameter: &'b FormalParameter<'b>) -> Option<Origin> {
        let shape = Self::annotated(fields, parameter);
        let decorators: Vec<&str> = parameter
            .decorators
            .iter()
            .map(|decorator| self.nodes.text(decorator.span))
            .collect();
        if decorators
            .iter()
            .any(|text| text.starts_with("@Body") || text.starts_with("@Args"))
        {
            return Some(Origin {
                sent: Sent::Body,
                shape,
            });
        }
        if decorators
            .iter()
            .any(|text| text.starts_with("@Query") || text.starts_with("@Param"))
        {
            return Some(Origin {
                sent: Sent::Address,
                shape,
            });
        }
        if let Some(schema) = self.procedure_input(function, parameter) {
            return Some(Origin {
                sent: Sent::Body,
                shape: fields.shape(schema),
            });
        }
        if self.is_resolver(function, parameter) {
            return Some(Origin {
                sent: Sent::Body,
                shape,
            });
        }
        let sent = match &parameter.pattern {
            _ if self.server => Sent::Body,
            BindingPattern::BindingIdentifier(name) if name.name == "query" => Sent::Address,
            _ => Sent::Argument,
        };
        Some(Origin { sent, shape })
    }

    fn procedure_input(&self, function: NodeId, parameter: &FormalParameter) -> Option<&'b str> {
        if !matches!(parameter.pattern, BindingPattern::ObjectPattern(_)) {
            return None;
        }
        let (_, AstKind::CallExpression(call)) = self.nodes.above(function) else {
            return None;
        };
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        let Expression::CallExpression(input) = &member.object else {
            return None;
        };
        match input.arguments.first().and_then(Argument::as_expression)? {
            Expression::Identifier(schema) => Some(schema.name.as_str()),
            _ => None,
        }
    }

    fn is_resolver(&self, function: NodeId, parameter: &FormalParameter) -> bool {
        let AstKind::ArrowFunctionExpression(arrow) = self.nodes.semantic.nodes().kind(function) else {
            return false;
        };
        let second = arrow
            .params
            .items
            .get(1)
            .is_some_and(|second| second.span == parameter.span);
        second
            && self.nodes.semantic.nodes().ancestor_ids(function).any(|id| {
                matches!(self.nodes.semantic.nodes().kind(id), AstKind::ObjectProperty(property)
                    if key_name(&property.key).is_some_and(|key| key == "Mutation" || key == "Query"))
            })
    }
}
