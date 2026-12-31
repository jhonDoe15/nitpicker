//! Whether an expression is a value that was just read from JSON and has no type yet, and what was made of it there.
use crate::typescript::lossy_json::project::{File, Top, declared};
use crate::typescript::lossy_json::reads::clients;
use crate::typescript::lossy_json::reads::wrappers::wrapper_of;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, ChainElement, Expression, ObjectPropertyKind};
use oxc_span::GetSpan;

const MAX_DEPTH: usize = 6;

/// How the value was read.
#[derive(Clone, Default)]
pub struct Raw {
    /// The kinds that are made of the text again while it is parsed.
    pub revived: Vec<&'static str>,
    pub all_revived: bool,
    /// It is a copy, made through JSON, of a value that held the real things.
    pub copied: bool,
}

const MADE: [(&str, &str); 14] = [
    ("new Date(", "Date"),
    ("parseISO(", "Date"),
    ("parseJSON(", "Date"),
    ("dayjs(", "Date"),
    ("new Map(", "Map"),
    ("new Set(", "Set"),
    ("new Map(", "ReadonlyMap"),
    ("new Set(", "ReadonlySet"),
    ("new RegExp(", "RegExp"),
    ("new Uint8Array(", "Uint8Array"),
    ("Buffer.from(", "Buffer"),
    ("BigInt(", "bigint"),
    ("new URL(", "URL"),
    ("new Decimal(", "Decimal"),
];

pub fn callee<'b>(call: &'b CallExpression<'b>) -> Option<(&'b str, Option<&'b Expression<'b>>)> {
    match call.callee.get_inner_expression() {
        Expression::Identifier(identifier) => Some((identifier.name.as_str(), None)),
        Expression::StaticMemberExpression(member) => Some((member.property.name.as_str(), Some(&member.object))),
        _ => None,
    }
}

pub fn is_json_call(file: &File, call: &CallExpression, method: &str) -> bool {
    matches!(callee(call), Some((name, Some(Expression::Identifier(owner))))
        if name == method && owner.name == "JSON" && file.nodes.symbol(owner).is_none())
}

pub fn made_in(text: &str) -> Vec<&'static str> {
    MADE.iter()
        .filter(|(sign, _)| text.contains(sign))
        .map(|(_, kind)| *kind)
        .collect()
}

/// What the second argument of `JSON.parse` makes.
fn reviver(file: &File, given: &Argument) -> Raw {
    let mut raw = Raw::default();
    match given.as_expression().map(Expression::get_inner_expression) {
        Some(value @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))) => {
            raw.revived = made_in(file.nodes.text(value.span()));
        }
        Some(Expression::Identifier(name)) => {
            let found = declared(file, &name.name, &mut |file, found| {
                let span = match found {
                    Top::Function(function) => function.span,
                    other => other.value().map_or(Default::default(), GetSpan::span),
                };
                made_in(file.nodes.text(span))
            });
            match found {
                Some(kinds) => raw.revived = kinds,
                None => raw.all_revived = true,
            }
        }
        Some(Expression::NullLiteral(_)) => {}
        _ => raw.all_revived = true,
    }
    raw
}

impl<'b> File<'b> {
    /// What `.json()` is called on may be a response: not a client of its own, which may read dates itself.
    fn is_response(&self, owner: &'b Expression<'b>, depth: usize) -> bool {
        let Expression::Identifier(name) = owner.get_inner_expression() else {
            let cloned = matches!(owner.get_inner_expression(), Expression::CallExpression(call)
                if matches!(callee(call), Some(("clone" | "fetch", _))));
            let member = matches!(owner.get_inner_expression(), Expression::StaticMemberExpression(_));
            return cloned || member || matches!(owner.get_inner_expression(), Expression::AwaitExpression(_));
        };
        let Some(symbol) = self.nodes.symbol(name) else {
            return true;
        };
        let nodes = self.nodes.semantic.nodes();
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let written = nodes
            .ancestor_kinds(declared)
            .take(2)
            .chain([nodes.kind(declared)])
            .find_map(|kind| match kind {
                AstKind::FormalParameter(parameter) => parameter.type_annotation.as_deref(),
                AstKind::VariableDeclarator(declarator) => declarator.type_annotation.as_deref(),
                _ => None,
            });
        if let Some(written) = written {
            let text = self.nodes.text(written.span);
            return ["Response", "Request", "any"].iter().any(|known| text.contains(known));
        }
        match self.nodes.initializer(name).map(Expression::get_inner_expression) {
            Some(Expression::NewExpression(made)) => {
                matches!(&made.callee, Expression::Identifier(name) if self.nodes.symbol(name).is_none()
                    && (name.name.ends_with("Response") || name.name.ends_with("Request")))
            }
            Some(init @ Expression::Identifier(_)) if depth < MAX_DEPTH => self.is_response(init, depth + 1),
            _ => true,
        }
    }

    /// The first parameter of a callback that is the step after one that has the value.
    fn passed_on(&self, name: &oxc_ast::ast::IdentifierReference, depth: usize) -> Option<Raw> {
        let symbol = self.nodes.symbol(name)?;
        let nodes = self.nodes.semantic.nodes();
        let declaration = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let mut above = std::iter::once(declaration).chain(nodes.ancestor_ids(declaration));
        let callback = above.find(|id| {
            matches!(
                nodes.kind(*id),
                AstKind::ArrowFunctionExpression(_) | AstKind::Function(_)
            )
        })?;
        let AstKind::CallExpression(call) = self.nodes.above(callback).1 else {
            return None;
        };
        match callee(call)? {
            ("then", Some(before)) => self.raw(before, depth + 1),
            _ => None,
        }
    }

    pub fn raw(&self, expression: &'b Expression<'b>, depth: usize) -> Option<Raw> {
        if depth > MAX_DEPTH {
            return None;
        }
        match expression.get_inner_expression() {
            Expression::AwaitExpression(waited) => self.raw(&waited.argument, depth),
            Expression::LogicalExpression(either) => {
                self.raw(&either.left, depth).or_else(|| self.raw(&either.right, depth))
            }
            Expression::ConditionalExpression(choice) => self
                .raw(&choice.consequent, depth)
                .or_else(|| self.raw(&choice.alternate, depth)),
            Expression::Identifier(name) => match self.nodes.initializer(name) {
                Some(init) => self.raw(init, depth + 1),
                None => self.passed_on(name, depth),
            },
            Expression::ObjectExpression(object) if depth > 0 => {
                let alone = object.properties.len() == 1;
                object.properties.iter().find_map(|each| match each {
                    ObjectPropertyKind::ObjectProperty(property) => self.raw(&property.value, depth + 1),
                    ObjectPropertyKind::SpreadProperty(spread) if alone => self.raw(&spread.argument, depth + 1),
                    ObjectPropertyKind::SpreadProperty(_) => None,
                })
            }
            Expression::StaticMemberExpression(member) => {
                let client = matches!(member.object.get_inner_expression(), Expression::AwaitExpression(waited)
                    if matches!(waited.argument.get_inner_expression(), Expression::CallExpression(call)
                        if member.property.name == "data" && clients::answers(self, call)));
                if client {
                    Some(Raw::default())
                } else {
                    self.raw(&member.object, depth + 1)
                }
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => self.raw_call(call, depth),
                ChainElement::StaticMemberExpression(member) => self.raw(&member.object, depth + 1),
                _ => None,
            },
            Expression::CallExpression(call) => self.raw_call(call, depth),
            _ => None,
        }
    }

    fn raw_call(&self, call: &'b CallExpression<'b>, depth: usize) -> Option<Raw> {
        if is_json_call(self, call, "parse") {
            let text = call.arguments.first()?.as_expression()?;
            let mut raw = call
                .arguments
                .get(1)
                .map_or_else(Raw::default, |given| reviver(self, given));
            raw.copied = matches!(text.get_inner_expression(), Expression::CallExpression(written)
                if is_json_call(self, written, "stringify")
                    && !matches!(written.arguments.first(), Some(Argument::ObjectExpression(_))));
            return Some(raw);
        }
        match callee(call)? {
            ("then", Some(_)) => {
                let step = call.arguments.first()?.as_expression()?;
                self.raw_step(step, depth)
            }
            ("json", Some(owner)) if call.arguments.is_empty() => {
                (self.is_response(owner, 0) || clients::reads_json(self, call)).then(Raw::default)
            }
            _ => wrapper_of(self, call).map(|wrapper| wrapper.raw),
        }
    }

    /// A callback or a function whose result is such a value.
    pub fn raw_step(&self, step: &'b Expression<'b>, depth: usize) -> Option<Raw> {
        match step.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => match arrow.get_expression() {
                Some(body) => self.raw(body, depth + 1),
                None => self
                    .returns(step.span())
                    .into_iter()
                    .find_map(|value| self.raw(value, depth + 1)),
            },
            Expression::FunctionExpression(_) => self
                .returns(step.span())
                .into_iter()
                .find_map(|value| self.raw(value, depth + 1)),
            _ => None,
        }
    }

    /// The values that the function at `span` returns, not those of functions inside it.
    pub fn returns(&self, span: oxc_span::Span) -> Vec<&'b Expression<'b>> {
        let mut own = None;
        let mut found = Vec::new();
        for (id, kind) in self.nodes.within(span) {
            match kind {
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) if own.is_none() => {
                    own = Some(id);
                    if let AstKind::ArrowFunctionExpression(arrow) = kind
                        && let Some(value) = arrow.get_expression()
                    {
                        found.push(value);
                    }
                }
                AstKind::ReturnStatement(statement) if self.nodes.function(id) == own => {
                    found.extend(statement.argument.as_ref());
                }
                _ => {}
            }
        }
        found
    }
}
