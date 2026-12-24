use super::lower::Lowering;
use super::{Binding, Choice, Expr, Prop};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, ArrayExpressionElement, BindingPattern, Expression, IdentifierReference};
use oxc_ast::ast::{ConditionalExpression, ImportDeclarationSpecifier, ObjectPropertyKind, PropertyKey, VariableDeclarator};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

fn key_name(key: &PropertyKey) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(name) => Some(name.name.to_string()),
        PropertyKey::StringLiteral(text) => text.value.as_str().map(String::from),
        _ => None,
    }
}

fn member(object: Expr, name: &str) -> Expr {
    match object {
        Expr::Import(source, whole) if whole == "*" => Expr::Import(source, name.to_string()),
        object => Expr::Member(Box::new(object), name.to_string()),
    }
}

impl<'b> Lowering<'b> {
    pub(super) fn expression(&mut self, expression: &'b Expression<'b>) -> Expr {
        match expression.get_inner_expression() {
            Expression::StringLiteral(text) => text.value.as_str().map_or(Expr::Unknown, |text| Expr::Str(text.into())),
            Expression::NumericLiteral(number) => Expr::Str(number.value.to_string()),
            Expression::NullLiteral(_) => Expr::Nothing,
            Expression::TemplateLiteral(template) => {
                let mut parts = Vec::new();
                for (at, quasi) in template.quasis.iter().enumerate() {
                    let cooked = quasi.value.cooked.and_then(|cooked| cooked.as_str());
                    parts.push(cooked.map_or(Expr::Unknown, |text| Expr::Str(text.to_string())));
                    parts.extend(template.expressions.get(at).map(|value| self.expression(value)));
                }
                Expr::Join(parts)
            }
            Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
                Expr::Join(vec![self.expression(&binary.left), self.expression(&binary.right)])
            }
            Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::And => {
                Expr::Either(Box::new(self.expression(&logical.left)), Box::new(self.expression(&logical.right)))
            }
            Expression::ConditionalExpression(choice) => self.choice(choice),
            Expression::AwaitExpression(wait) => self.expression(&wait.argument),
            Expression::AssignmentExpression(assignment) => self.expression(&assignment.right),
            Expression::Identifier(name) => self.identifier(name),
            Expression::StaticMemberExpression(access) => {
                member(self.expression(&access.object), &access.property.name)
            }
            Expression::ChainExpression(chain) => match chain.expression.as_member_expression() {
                Some(access) => match access.static_property_name().and_then(|name| name.as_str()) {
                    Some(name) => member(self.expression(access.object()), name),
                    None => Expr::Unknown,
                },
                None => Expr::Unknown,
            },
            Expression::CallExpression(call) => {
                let args = self.arguments(&call.arguments);
                match (self.expression(&call.callee), args.first()) {
                    (Expr::Global(name), Some(Expr::Str(source))) if name == "require" => {
                        Expr::Import(source.clone(), "*".to_string())
                    }
                    (callee, _) => Expr::Call(Box::new(callee), args),
                }
            }
            Expression::NewExpression(new) => {
                let callee = self.expression(&new.callee);
                Expr::New(Box::new(callee), self.arguments(&new.arguments))
            }
            Expression::ObjectExpression(object) => Expr::Object(
                object.properties.iter().map(|property| self.property(property)).collect(),
            ),
            Expression::ArrayExpression(array) => Expr::Array(
                array
                    .elements
                    .iter()
                    .map(|element| match element {
                        ArrayExpressionElement::SpreadElement(spread) => {
                            Expr::Spread(Box::new(self.expression(&spread.argument)))
                        }
                        element => element.as_expression().map_or(Expr::Unknown, |value| self.expression(value)),
                    })
                    .collect(),
            ),
            Expression::FunctionExpression(function) => self.function_at(function.span),
            Expression::ArrowFunctionExpression(arrow) => self.function_at(arrow.span),
            _ => Expr::Unknown,
        }
    }

    fn choice(&mut self, choice: &'b ConditionalExpression<'b>) -> Expr {
        let mut test = choice.test.get_inner_expression();
        let mut is_negated = false;
        while let Expression::UnaryExpression(unary) = test
            && unary.operator == UnaryOperator::LogicalNot
        {
            (test, is_negated) = (unary.argument.get_inner_expression(), !is_negated);
        }
        let written = self.text(test).to_string();
        let mut asks_absence = false;
        if let Expression::BinaryExpression(binary) = test
            && binary.operator.is_equality()
        {
            let is_absent = |side: &Expression| {
                matches!(side, Expression::NullLiteral(_))
                    || matches!(side, Expression::Identifier(name) if name.name == "undefined")
            };
            let other = match (is_absent(&binary.left), is_absent(&binary.right)) {
                (false, true) => Some(&binary.left),
                (true, false) => Some(&binary.right),
                _ => None,
            };
            if let Some(other) = other {
                use BinaryOperator::{Inequality, StrictInequality};
                is_negated ^= matches!(binary.operator, Inequality | StrictInequality);
                (test, asks_absence) = (other.get_inner_expression(), true);
            }
        }
        let tested = self.expression(test);
        Expr::Choice(Box::new(Choice {
            test: match asks_absence {
                true => format!("{} is absent", self.text(test)),
                false => written,
            },
            is_negated,
            tested,
            asks_absence,
            then: self.expression(&choice.consequent),
            otherwise: self.expression(&choice.alternate),
        }))
    }

    fn property(&mut self, property: &'b ObjectPropertyKind<'b>) -> Prop {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => Prop::Spread(self.expression(&spread.argument)),
            ObjectPropertyKind::ObjectProperty(property) => match key_name(&property.key) {
                Some(name) => Prop::Pair(name, self.expression(&property.value)),
                None => Prop::Computed,
            },
        }
    }

    pub(super) fn arguments(&mut self, arguments: &'b [Argument<'b>]) -> Vec<Expr> {
        arguments
            .iter()
            .map(|argument| match argument {
                Argument::SpreadElement(spread) => Expr::Spread(Box::new(self.expression(&spread.argument))),
                argument => argument.as_expression().map_or(Expr::Unknown, |value| self.expression(value)),
            })
            .collect()
    }

    pub(super) fn function_at(&self, span: oxc_span::Span) -> Expr {
        let found = self.nodes.within(span).find(|(id, kind)| kind.span() == span && self.functions.contains_key(id));
        found.map_or(Expr::Unknown, |(id, _)| Expr::Function(self.functions[&id]))
    }

    pub(super) fn identifier(&mut self, name: &IdentifierReference<'b>) -> Expr {
        match self.nodes.symbol(name) {
            Some(symbol) => self.symbol(symbol),
            None if name.name == "undefined" => Expr::Nothing,
            None => Expr::Global(name.name.to_string()),
        }
    }

    pub(super) fn symbol(&mut self, symbol: SymbolId) -> Expr {
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        match self.nodes.declaration(symbol) {
            AstKind::FormalParameter(_) => self.parameter(declared, symbol, false),
            AstKind::FormalParameterRest(_) => self.parameter(declared, symbol, true),
            _ => Expr::Var(self.binding(symbol)),
        }
    }

    fn parameter(&mut self, declared: NodeId, symbol: SymbolId, is_rest: bool) -> Expr {
        let nodes = self.nodes.semantic.nodes();
        let Some(owner) = nodes.ancestor_ids(declared).find(|above| self.functions.contains_key(above)) else {
            return Expr::Unknown;
        };
        let params = match nodes.kind(owner) {
            AstKind::Function(function) => &function.params,
            AstKind::ArrowFunctionExpression(arrow) => &arrow.params,
            _ => return Expr::Unknown,
        };
        if self.nodes.semantic.scoping().symbol_is_mutated(symbol) {
            return Expr::Unknown;
        }
        let function = self.functions[&owner];
        let is_it = |pattern: &BindingPattern| {
            matches!(pattern, BindingPattern::BindingIdentifier(name) if name.symbol_id.get() == Some(symbol))
        };
        match is_rest {
            true => Expr::Rest(function, params.items.len()),
            false => match params.items.iter().position(|param| is_it(&param.pattern)) {
                Some(index) => Expr::Param(function, index),
                None => self.destructured(symbol),
            },
        }
    }

    fn destructured(&mut self, symbol: SymbolId) -> Expr {
        if let Some(index) = self.bound.get(&symbol) {
            return Expr::Var(*index);
        }
        let name = self.nodes.semantic.scoping().symbol_name(symbol).to_string();
        let index = self.module.bindings.len();
        self.module.bindings.push(Binding { name, value: Expr::Unknown, is_changed: false });
        self.bound.insert(symbol, index);
        Expr::Var(index)
    }

    pub(super) fn binding(&mut self, symbol: SymbolId) -> usize {
        if let Some(index) = self.bound.get(&symbol) {
            return *index;
        }
        let index = self.module.bindings.len();
        let name = self.nodes.semantic.scoping().symbol_name(symbol).to_string();
        let is_changed = self.nodes.semantic.scoping().symbol_is_mutated(symbol);
        self.module.bindings.push(Binding { name, value: Expr::Unknown, is_changed });
        self.bound.insert(symbol, index);
        let value = self.declared(symbol);
        self.module.bindings[index].value = value;
        index
    }

    fn declared(&mut self, symbol: SymbolId) -> Expr {
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        match self.nodes.declaration(symbol) {
            AstKind::VariableDeclarator(declarator) => self.declarator(declarator, symbol),
            AstKind::Function(function) => self.function_at(function.span),
            AstKind::ImportSpecifier(_)
            | AstKind::ImportDefaultSpecifier(_)
            | AstKind::ImportNamespaceSpecifier(_) => self.imported(declared, symbol),
            _ => Expr::Unknown,
        }
    }

    fn declarator(&mut self, declarator: &'b VariableDeclarator<'b>, symbol: SymbolId) -> Expr {
        let Some(init) = &declarator.init else { return Expr::Unknown };
        match &declarator.id {
            BindingPattern::BindingIdentifier(_) => self.expression(init),
            BindingPattern::ObjectPattern(pattern) => {
                let found = pattern.properties.iter().find(|property| {
                    property.value.get_binding_identifiers().iter().any(|name| name.symbol_id.get() == Some(symbol))
                });
                match found.and_then(|property| key_name(&property.key)) {
                    Some(name) => member(self.expression(init), &name),
                    None => Expr::Unknown,
                }
            }
            _ => Expr::Unknown,
        }
    }

    fn imported(&mut self, specifier: NodeId, symbol: SymbolId) -> Expr {
        let nodes = self.nodes.semantic.nodes();
        let above = nodes.ancestor_ids(specifier).find_map(|above| match nodes.kind(above) {
            AstKind::ImportDeclaration(import) => Some(import),
            _ => None,
        });
        let Some(import) = above else { return Expr::Unknown };
        let Some(source) = import.source.value.as_str() else { return Expr::Unknown };
        let name = import.specifiers.iter().flatten().find(|each| each.local().symbol_id.get() == Some(symbol));
        let name = match name {
            Some(ImportDeclarationSpecifier::ImportSpecifier(named)) => named.imported.name().to_string(),
            Some(ImportDeclarationSpecifier::ImportDefaultSpecifier(_)) => "default".to_string(),
            _ => "*".to_string(),
        };
        Expr::Import(source.to_string(), name)
    }
}
