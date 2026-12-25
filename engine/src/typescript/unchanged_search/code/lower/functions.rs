//! Functions and classes.
use super::super::types::key_name;
use super::super::{Class, Field, From, Function, FunctionId, Id, Kind, Parameter};
use super::{Builder, annotation};
use oxc_ast::ast::{
    self, ArrowFunctionExpression, ClassElement, Expression, FormalParameters, MethodDefinitionKind, TSAccessibility,
};
use oxc_span::GetSpan;

impl Builder<'_> {
    /// Keeps a place for a function, so that its number is known while its parameters are read.
    fn reserved(&mut self, name: Option<String>) -> FunctionId {
        self.module.functions.push(Function {
            node: 0,
            name,
            parameters: Vec::new(),
            defaults: Vec::new(),
            body: 0,
            is_expression: false,
            waits: false,
            yields: false,
            is_arrow: false,
            returns: None,
            class: None,
        });
        self.module.functions.len() - 1
    }

    fn parameters(&mut self, function: FunctionId, parameters: &FormalParameters) -> Vec<Parameter> {
        let mut found = Vec::new();
        for (index, one) in parameters.items.iter().enumerate() {
            let bound = self.pattern(&one.pattern, Some(From::Parameter(function, index)));
            let symbol = one.pattern.get_binding_identifier().and_then(Self::bound);
            let written = annotation(one.type_annotation.as_deref());
            if let Some(symbol) = symbol {
                self.module.symbols[symbol].written.clone_from(&written);
            }
            let default = one.initializer.as_ref().map(|value| self.expression(value));
            let default = default.or_else(|| bound.defaults.first().copied().filter(|_| symbol.is_some()));
            let others = bound.defaults.into_iter().filter(|id| Some(*id) != default);
            self.module.functions[function].defaults.extend(others);
            found.push(Parameter {
                default,
                written,
                rest: false,
            });
        }
        if let Some(rest) = &parameters.rest {
            let bound = self.pattern(&rest.rest.argument, Some(From::Parameter(function, found.len())));
            self.module.functions[function].defaults.extend(bound.defaults);
            let symbol = rest.rest.argument.get_binding_identifier().and_then(Self::bound);
            let written = annotation(rest.type_annotation.as_deref());
            if let Some(symbol) = symbol {
                self.module.symbols[symbol].written.clone_from(&written);
            }
            found.push(Parameter {
                default: None,
                written,
                rest: true,
            });
        }
        found
    }

    pub fn arrow(&mut self, arrow: &ArrowFunctionExpression, name: Option<String>) -> Id {
        let index = self.reserved(name);
        let parameters = self.parameters(index, &arrow.params);
        let (body, is_expression) = match arrow.get_expression() {
            Some(expression) => (self.expression(expression), true),
            None => {
                let statements = arrow
                    .get_function_body()
                    .map_or(Vec::new(), |body| self.statements(&body.statements));
                (self.add(Kind::List(statements), arrow.body.span()), false)
            }
        };
        let node = self.add(Kind::Function(index), arrow.span);
        let function = &mut self.module.functions[index];
        (function.node, function.parameters, function.body) = (node, parameters, body);
        (function.is_expression, function.is_arrow, function.waits) = (is_expression, true, arrow.r#async);
        function.returns = annotation(arrow.return_type.as_deref());
        node
    }

    pub fn function(&mut self, written: &ast::Function, name: Option<String>) -> Id {
        let own = written.id.as_ref().map(|id| id.name.to_string());
        let index = self.reserved(own.or(name));
        let parameters = self.parameters(index, &written.params);
        let statements = written
            .body
            .as_ref()
            .map_or(Vec::new(), |body| self.statements(&body.statements));
        let span = written.body.as_ref().map_or(written.span, |body| body.span);
        let body = self.add(Kind::List(statements), span);
        let node = self.add(Kind::Function(index), written.span);
        let function = &mut self.module.functions[index];
        (function.node, function.parameters, function.body) = (node, parameters, body);
        (function.waits, function.yields) = (written.r#async, written.generator);
        function.returns = annotation(written.return_type.as_deref());
        node
    }

    fn method(&mut self, class: usize, method: &ast::MethodDefinition) {
        if method.value.body.is_none() {
            return;
        }
        let name = key_name(&method.key).filter(|_| !method.computed);
        let node = self.function(&method.value, name.clone());
        let Kind::Function(index) = self.module.nodes[node].kind else {
            return;
        };
        self.module.functions[index].class = Some(class);
        if method.kind == MethodDefinitionKind::Constructor {
            self.module.classes[class].constructor = Some(index);
            let owned = method
                .value
                .params
                .items
                .iter()
                .filter(|one| one.accessibility.is_some() || one.readonly);
            for one in owned {
                let Some(name) = one.pattern.get_binding_identifier() else {
                    continue;
                };
                self.module.classes[class].fields.push(Field {
                    name: name.name.to_string(),
                    value: None,
                    is_private: one.accessibility == Some(TSAccessibility::Private),
                    written: annotation(one.type_annotation.as_deref()),
                });
            }
            return;
        }
        if let Some(name) = name
            .as_ref()
            .filter(|_| method.kind != MethodDefinitionKind::Method && !method.r#static)
        {
            self.module.classes[class].accessors.push((name.clone(), index));
        }
        let plain = method.kind == MethodDefinitionKind::Method && !method.r#static;
        let kept = name.filter(|_| plain).unwrap_or_else(|| "?".to_string());
        self.module.classes[class].methods.push((kept, index));
    }

    pub fn class(&mut self, written: &ast::Class) -> Id {
        let base = match written.heritage.as_ref().map(|heritage| &heritage.expression) {
            Some(Expression::Identifier(name)) => self.symbol(name),
            _ => None,
        };
        let extends = written.heritage.is_some();
        self.module.classes.push(Class {
            extends,
            base,
            ..Class::default()
        });
        let class = self.module.classes.len() - 1;
        for element in &written.body.body {
            match element {
                ClassElement::MethodDefinition(method) => self.method(class, method),
                ClassElement::PropertyDefinition(property) if !property.r#static => {
                    let Some(name) = key_name(&property.key).filter(|_| !property.computed) else {
                        continue;
                    };
                    let value = property.value.as_ref().map(|value| self.expression(value));
                    if let Some(Kind::Function(function)) = value.map(|value| &self.module.nodes[value].kind) {
                        let function = *function;
                        self.module.functions[function].class = Some(class);
                        self.module.functions[function].name = Some(name.clone());
                        self.module.classes[class].methods.push((name.clone(), function));
                    }
                    let is_private = name.starts_with('#') || property.accessibility == Some(TSAccessibility::Private);
                    let written = annotation(property.type_annotation.as_deref());
                    self.module.classes[class].fields.push(Field {
                        name,
                        value,
                        is_private,
                        written,
                    });
                }
                _ => {}
            }
        }
        let node = self.add(Kind::Class(class), written.span);
        self.module.classes[class].node = node;
        node
    }
}
