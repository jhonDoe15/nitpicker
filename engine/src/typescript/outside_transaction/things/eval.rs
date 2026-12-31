use super::{Callable, Env, Thing, World};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, IdentifierReference, LogicalOperator, PropertyKey};
use oxc_span::{GetSpan, Span};
use std::rc::Rc;

const MAX_DEPTH: usize = 24;
const MAX_STEPS: usize = 20_000;

pub fn key_name<'k>(key: &'k PropertyKey) -> Option<&'k str> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.as_str()),
        PropertyKey::StringLiteral(text) => text.value.as_str(),
        _ => None,
    }
}

fn path_of(pattern: &BindingPattern, name: &str, path: &mut Vec<String>) -> bool {
    match pattern {
        BindingPattern::BindingIdentifier(identifier) => identifier.name == name,
        BindingPattern::ObjectPattern(object) => object.properties.iter().any(|property| {
            let Some(key) = key_name(&property.key) else {
                return false;
            };
            path.push(key.to_string());
            let found = path_of(&property.value, name, path);
            if !found {
                path.pop();
            }
            found
        }),
        BindingPattern::ArrayPattern(array) => array.elements.iter().flatten().any(|element| {
            path.push("[]".to_string());
            let found = path_of(element, name, path);
            if !found {
                path.pop();
            }
            found
        }),
        BindingPattern::AssignmentPattern(assignment) => path_of(&assignment.left, name, path),
    }
}

impl<'a> World<'_, 'a> {
    pub fn eval(&mut self, module: usize, expression: &'a Expression<'a>, env: &Env<'a>, depth: usize) -> Thing<'a> {
        self.steps = self.steps.saturating_add(1);
        if depth > MAX_DEPTH || self.steps > MAX_STEPS {
            return Thing::Unknown("deep".to_string());
        }
        match expression.get_inner_expression() {
            Expression::Identifier(identifier) => self.name(module, identifier, env, depth + 1),
            Expression::ThisExpression(this) => self.this(module, this.span),
            Expression::StaticMemberExpression(member) => {
                let object = self.eval(module, &member.object, env, depth + 1);
                self.member(object, member.property.name.as_str(), env, depth + 1)
            }
            Expression::PrivateFieldExpression(member) => {
                let object = self.eval(module, &member.object, env, depth + 1);
                self.member(object, member.field.name.as_str(), env, depth + 1)
            }
            Expression::ChainExpression(chain) => match chain.expression.as_member_expression() {
                Some(found) => {
                    let object = self.eval(module, found.object(), env, depth + 1);
                    let name = found
                        .static_property_name()
                        .and_then(|name| name.as_str())
                        .unwrap_or("[]");
                    self.member(object, name, env, depth + 1)
                }
                None => Thing::Unknown("chain".to_string()),
            },
            Expression::CallExpression(call) => self.called(module, call, env, depth + 1),
            Expression::NewExpression(new) => self.made(module, new, env, depth + 1),
            Expression::AwaitExpression(waited) => self.eval(module, &waited.argument, env, depth + 1),
            Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::And => {
                let left = self.eval(module, &logical.left, env, depth + 1);
                if matches!(left, Thing::Missing) {
                    return self.eval(module, &logical.right, env, depth + 1);
                }
                let fallback = logical.right.get_inner_expression();
                let right = self.eval(module, &logical.right, env, depth + 1);
                match (fallback, self.client_of(&right)) {
                    (Expression::NewExpression(_) | Expression::CallExpression(_), Some(_)) => right,
                    _ => Thing::Unknown(format!("choice:{module}:{}", logical.span.start)),
                }
            }
            Expression::ObjectExpression(object) => Thing::Object(module, object),
            Expression::ArrowFunctionExpression(arrow) => {
                let this = self.this(module, arrow.span);
                Thing::Function(module, Callable::Arrow(arrow), Some(Rc::new(this)))
            }
            Expression::FunctionExpression(function) => Thing::Function(module, Callable::Function(function), None),
            Expression::ClassExpression(class) => Thing::Class(module, class),
            other => Thing::Unknown(format!("value:{module}:{}", other.span().start)),
        }
    }

    fn this(&mut self, module: usize, span: Span) -> Thing<'a> {
        match self.enclosing_class(module, span) {
            Some(class) => Thing::Instance(module, class),
            None => Thing::Unknown("this".to_string()),
        }
    }

    pub fn name(&mut self, module: usize, id: &IdentifierReference, env: &Env<'a>, depth: usize) -> Thing<'a> {
        let current = self.module(module);
        let scoping = current.semantic.scoping();
        let symbol = id
            .reference_id
            .get()
            .and_then(|reference| scoping.get_reference(reference).symbol_id());
        let Some(symbol) = symbol else {
            return Thing::Unknown(id.name.to_string());
        };
        if let Some(bound) = env.get(&(module, symbol)) {
            return bound.clone();
        }
        if scoping.symbol_scope_id(symbol) == scoping.root_scope_id() && current.imports.contains_key(id.name.as_str())
        {
            return self.imported(module, id.name.as_str(), depth);
        }
        self.declared(module, symbol, env, depth)
    }

    pub fn declared(
        &mut self,
        module: usize,
        symbol: oxc_semantic::SymbolId,
        env: &Env<'a>,
        depth: usize,
    ) -> Thing<'a> {
        let current = self.module(module);
        let name = current.semantic.scoping().symbol_name(symbol).to_string();
        let node = current.semantic.scoping().symbol_declaration(symbol);
        let unknown = Thing::Unknown(format!("local:{module}:{}:{name}", node.index()));
        match current.semantic.nodes().kind(node) {
            AstKind::VariableDeclarator(declarator) => {
                let Some(init) = &declarator.init else {
                    return unknown;
                };
                if let Some(registry) = self.registry(module, &name, init, env, depth) {
                    return registry;
                }
                let mut path = Vec::new();
                if !path_of(&declarator.id, &name, &mut path) {
                    return unknown;
                }
                let start = self.eval(module, init, env, depth + 1);
                path.iter()
                    .fold(start, |thing, key| self.member(thing, key, env, depth + 1))
            }
            AstKind::FormalParameter(parameter) => {
                let mut path = Vec::new();
                if !path_of(&parameter.pattern, &name, &mut path) {
                    return unknown;
                }
                if let Some(injected) = self.injected(module, parameter, depth) {
                    return path
                        .iter()
                        .fold(injected, |thing, key| self.member(thing, key, env, depth + 1));
                }
                let start = match &parameter.initializer {
                    Some(value) => self.eval(module, value, env, depth + 1),
                    None => Thing::Unknown(format!("param:{module}:{}", parameter.span.start)),
                };
                path.iter()
                    .fold(start, |thing, key| self.member(thing, key, env, depth + 1))
            }
            AstKind::Function(function) => Thing::Function(module, Callable::Function(function), None),
            AstKind::Class(class) => Thing::Class(module, class),
            _ => unknown,
        }
    }

    pub fn top(&mut self, module: usize, local: &str, depth: usize) -> Thing<'a> {
        use crate::typescript::value_flow::Top;
        let current = self.module(module);
        let empty = Env::new();
        match current.tops.get(local) {
            Some(Top::Function(function)) => Thing::Function(module, Callable::Function(function), None),
            Some(Top::Class(class)) => Thing::Class(module, class),
            Some(Top::Variable(declarator)) => {
                let found = declarator
                    .id
                    .get_binding_identifiers()
                    .into_iter()
                    .find(|id| id.name == local);
                match found.and_then(|id| id.symbol_id.get()) {
                    Some(symbol) => self.declared(module, symbol, &empty, depth + 1),
                    None => Thing::Unknown(format!("top:{module}:{local}")),
                }
            }
            Some(Top::Expression(value)) => self.eval(module, value, &empty, depth + 1),
            None => Thing::Unknown(format!("top:{module}:{local}")),
        }
    }

    pub fn imported(&mut self, module: usize, local: &str, depth: usize) -> Thing<'a> {
        let current = self.module(module);
        let Some(import) = current.imports.get(local).cloned() else {
            return Thing::Unknown(local.to_string());
        };
        self.required(module, &import.source, import.name.as_deref(), depth)
    }

    pub fn required(&mut self, module: usize, source: &str, name: Option<&str>, depth: usize) -> Thing<'a> {
        use crate::typescript::value_flow::Exported;
        let package = || Thing::Package(source.to_string(), name.unwrap_or("*").to_string());
        if depth > MAX_DEPTH {
            return package();
        }
        let Some(found) = self.project.follow(module, source) else {
            return package();
        };
        if self
            .module(found)
            .path
            .components()
            .any(|part| part.as_os_str() == "node_modules")
        {
            return package();
        }
        let Some(name) = name else {
            return Thing::Namespace(found);
        };
        match self.project.find(found, name, 0) {
            Some(Exported::Here(at, local)) if local == "*" => Thing::Namespace(at),
            Some(Exported::Here(at, local)) => self.top(at, &local, depth + 1),
            _ if name == "default" => Thing::Namespace(found),
            _ => package(),
        }
    }
}
