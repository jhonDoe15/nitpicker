//! The environment object handed on as a whole: to a function, a schema, a copy or a default.
use super::super::super::apps::Bundler;
use super::super::module::literal;
use super::super::reads::usage::names_read;
use super::super::reads::{key_text, parser};
use super::{Asked, Handed, Live, Want};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, FormalParameters, ObjectExpression, ObjectPropertyKind,
};
use oxc_semantic::NodeId;
use oxc_span::GetSpan;

impl<'m, 'b> Live<'m, 'b> {
    /// The public variables a module names as keys of an object, without reading each of them literally.
    fn wanted_keys(&self) -> Vec<String> {
        let text = self.module.parsed.text;
        let names = self.module.semantic.nodes().iter().filter_map(|node| {
            let AstKind::ObjectProperty(property) = node.kind() else {
                return None;
            };
            let name = key_text(&property.key).filter(|name| self.app.is_public(name))?;
            let reads = [format!("env.{name}"), format!("env['{name}']"), format!("env[\"{name}\"]")];
            (!reads.iter().any(|read| text.contains(read))).then_some(name)
        });
        names.collect()
    }

    /// `id` is the environment object, used as a value.
    pub(super) fn handed(&mut self, id: NodeId) {
        if self.app.bundler != Bundler::Next {
            return;
        }
        let place = self.module.place(self.module.span(id));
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
                let names = self.wanted_keys();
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

    fn handed_to(&mut self, call: &CallExpression, argument: usize, place: (usize, usize), own: Vec<String>) {
        let names = self.wanted_keys();
        self.report_environment(names, &own, self.module.parsed.path, place);
        let (callee, handed) = match parser(&call.callee) {
            Some(schema) => (schema, Handed::Schema(own)),
            None => (call.callee.get_inner_expression(), Handed::Environment(own)),
        };
        let file = self.module.parsed.path.to_string();
        let asked = Some(Asked { file, place, argument, handed });
        match callee.get_inner_expression() {
            Expression::Identifier(identifier) => {
                if let Some(symbol) = self.module.symbol(identifier) {
                    self.symbol(symbol, &Want { asked, ..Want::default() });
                }
            }
            Expression::CallExpression(built) => {
                for each in built.arguments.iter().filter_map(|each| each.as_expression()) {
                    if let Expression::ObjectExpression(object) = each {
                        let keys = object.properties.iter().filter_map(|property| match property {
                            ObjectPropertyKind::ObjectProperty(property) => key_text(&property.key),
                            ObjectPropertyKind::SpreadProperty(spread) => literal(&spread.argument),
                        });
                        let own = match &asked {
                            Some(Asked { handed: Handed::Schema(own), .. }) => own.clone(),
                            _ => Vec::new(),
                        };
                        self.report_environment(keys.collect(), &own, self.module.parsed.path, place);
                    }
                }
            }
            _ => {}
        }
    }

    /// The function that is given the environment: what it reads from the parameter, or hands on again.
    pub(super) fn handed_in(&mut self, params: &'b FormalParameters<'b>, asked: &Asked, own: &[String]) {
        let Some(parameter) = params.items.get(asked.argument) else {
            return;
        };
        if let BindingPattern::ObjectPattern(pattern) = &parameter.pattern {
            let names = pattern.properties.iter().filter_map(|property| key_text(&property.key)).collect();
            return self.report_environment(names, own, &asked.file, asked.place);
        }
        let Some(symbol) = parameter.pattern.get_binding_identifier().and_then(|id| id.symbol_id.get()) else {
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
                let asked = Some(Asked { argument, ..asked.clone() });
                self.symbol(callee, &Want { asked, ..Want::default() });
            }
        }
    }

    /// `load(env = process.env)`, when the caller leaves the parameter out.
    pub(super) fn defaults(&mut self, params: &FormalParameters, given: usize) {
        for parameter in params.items.iter().skip(given) {
            let Some(initial) = &parameter.initializer else {
                continue;
            };
            let symbol = parameter.pattern.get_binding_identifier().and_then(|id| id.symbol_id.get());
            if let (Some(_), Some(symbol)) = (self.module.written(initial), symbol) {
                let names = names_read(self.module, symbol);
                let place = self.module.place(initial.span());
                self.report_environment(names, &[], self.module.parsed.path, place);
            }
        }
    }
}
