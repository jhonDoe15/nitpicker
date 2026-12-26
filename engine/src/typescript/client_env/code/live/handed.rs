//! The environment object handed on as a whole: to a function, a schema, a copy or a default.
use super::super::super::apps::Bundler;
use super::super::reads::usage::names_read;
use super::super::reads::{key_text, parser};
use super::{Asked, Handed, Live, Want};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, FormalParameters, ObjectExpression, ObjectPropertyKind,
};
use oxc_semantic::NodeId;
use oxc_span::GetSpan;

impl<'b> Live<'_, 'b> {
    /// The public variables that the settings around `id`, or a constant they name, have as keys, without reading each
    /// of them literally.
    fn wanted_keys(&self, id: NodeId) -> Vec<String> {
        let text = self.module.parsed.text;
        let nodes = self.module.semantic.nodes();
        let call = nodes
            .ancestors(id)
            .find(|above| matches!(above.kind(), AstKind::CallExpression(_)));
        let around = call.map_or(self.module.span(id), |call| call.kind().span());
        let named = self.module.within(around).filter_map(|(_, kind)| match kind {
            AstKind::IdentifierReference(identifier) => {
                self.module.initializer(identifier).map(oxc_span::GetSpan::span)
            }
            _ => None,
        });
        let parts = std::iter::once(around).chain(named);
        let names = parts.flat_map(|part| self.module.within(part)).filter_map(|(_, kind)| {
            let AstKind::ObjectProperty(property) = kind else {
                return None;
            };
            let name = key_text(&property.key).filter(|name| self.app.is_public(name))?;
            let reads = [
                format!("env.{name}"),
                format!("env['{name}']"),
                format!("env[\"{name}\"]"),
            ];
            (!reads.iter().any(|read| text.contains(read))).then_some(name)
        });
        names.collect()
    }

    /// `id` is the environment object, used as a value.
    pub(super) fn handed(&mut self, id: NodeId) {
        if self.app.bundler != Bundler::Next || self.is_effect {
            return;
        }
        let place = self.module.parsed.place(self.module.span(id));
        let start = self.module.span(id).start;
        let (above, kind) = self.module.above(id);
        match kind {
            AstKind::CallExpression(call) => {
                if let Some(argument) = call.arguments.iter().position(|each| each.span().start == start) {
                    self.handed_to(call, argument, place, Vec::new());
                }
            }
            AstKind::ObjectProperty(property)
                if key_text(&property.key).is_some_and(|key| key.starts_with("runtimeEnv")) =>
            {
                let names = self.wanted_keys(id);
                self.report_environment(names, &[], self.module.parsed.path, place);
            }
            AstKind::SpreadElement(_) => {
                let (object, kind) = self.module.above(above);
                if let AstKind::ObjectExpression(literal) = kind {
                    self.copied(object, literal, place);
                }
            }
            _ => {}
        }
    }

    /// `{ ...process.env, theme }`.
    fn copied(&mut self, object: NodeId, written: &ObjectExpression, place: (usize, usize)) {
        let own: Vec<String> = written
            .properties
            .iter()
            .filter_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => key_text(&property.key),
                ObjectPropertyKind::SpreadProperty(_) => None,
            })
            .collect();
        match self.module.above(object).1 {
            AstKind::VariableDeclarator(declarator) => {
                if let Some(symbol) = declarator.id.get_binding_identifier().and_then(|id| id.symbol_id.get()) {
                    let names = names_read(self.module, symbol);
                    self.report_environment(names, &own, self.module.parsed.path, place);
                }
            }
            AstKind::CallExpression(call) => {
                let start = written.span.start;
                if let Some(argument) = call.arguments.iter().position(|each| each.span().start == start) {
                    self.handed_to(call, argument, place, own);
                }
            }
            _ => {}
        }
    }

    fn handed_to(&mut self, call: &'b CallExpression<'b>, argument: usize, place: (usize, usize), own: Vec<String>) {
        let file = self.module.parsed.path.to_string();
        let want = |handed| Want {
            asked: Some(Asked {
                file,
                place,
                argument,
                handed,
            }),
            ..Want::default()
        };
        if let Some(schema) = parser(&call.callee) {
            return self.schema(schema, &want(Handed::Schema(own)));
        }
        if let Expression::Identifier(callee) = call.callee.get_inner_expression()
            && let Some(symbol) = self.module.symbol(callee)
        {
            self.symbol(symbol, &want(Handed::Environment(own)));
        }
    }

    /// The function that is given the environment: what it reads from the parameter, or hands on again.
    pub(super) fn handed_in(&mut self, params: &'b FormalParameters<'b>, asked: &Asked, own: &[String]) {
        let Some(parameter) = params.items.get(asked.argument) else {
            return;
        };
        if let BindingPattern::ObjectPattern(pattern) = &parameter.pattern {
            let names = pattern
                .properties
                .iter()
                .filter_map(|property| key_text(&property.key))
                .collect();
            return self.report_environment(names, own, &asked.file, asked.place);
        }
        let Some(symbol) = parameter
            .pattern
            .get_binding_identifier()
            .and_then(|id| id.symbol_id.get())
        else {
            return;
        };
        let names = names_read(self.module, symbol);
        self.report_environment(names, own, &asked.file, asked.place);
        let module = self.module;
        for id in module.uses(symbol) {
            let start = module.span(id).start;
            let AstKind::CallExpression(call) = module.above(id).1 else {
                continue;
            };
            let argument = call.arguments.iter().position(|each| each.span().start == start);
            let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
                continue;
            };
            if let (Some(argument), Some(callee)) = (argument, module.symbol(callee)) {
                let asked = Some(Asked {
                    argument,
                    ..asked.clone()
                });
                self.symbol(
                    callee,
                    &Want {
                        asked,
                        ..Want::default()
                    },
                );
            }
        }
    }

    /// `load(env = process.env)`, when the caller leaves the parameter out.
    pub(super) fn defaults(&mut self, params: &FormalParameters, given: usize) {
        for parameter in params.items.iter().skip(given) {
            let Some(initial) = &parameter.initializer else {
                continue;
            };
            let symbol = parameter
                .pattern
                .get_binding_identifier()
                .and_then(|id| id.symbol_id.get());
            if let (Some(_), Some(symbol)) = (self.module.written(initial), symbol) {
                let names = names_read(self.module, symbol);
                let place = self.module.parsed.place(initial.span());
                self.report_environment(names, &[], self.module.parsed.path, place);
            }
        }
    }
}
