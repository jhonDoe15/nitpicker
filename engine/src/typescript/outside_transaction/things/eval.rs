use super::{At, Callable, Env, Thing, World};
use crate::typescript::syntax::key_name;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, Expression, FormalParameter, IdentifierReference, LogicalExpression, LogicalOperator,
    VariableDeclarator,
};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};
use std::rc::Rc;

const MAX_DEPTH: usize = 24;
const MAX_STEPS: usize = 20_000;

struct Search<'s> {
    name: &'s str,
    path: Vec<String>,
}

impl Search<'_> {
    fn found_in(&mut self, pattern: &BindingPattern) -> bool {
        match pattern {
            BindingPattern::BindingIdentifier(identifier) => identifier.name == self.name,
            BindingPattern::ObjectPattern(object) => object
                .properties
                .iter()
                .any(|property| key_name(&property.key).is_some_and(|key| self.under(key, &property.value))),
            BindingPattern::ArrayPattern(array) => array
                .elements
                .iter()
                .flatten()
                .any(|element| self.under("[]".to_string(), element)),
            BindingPattern::AssignmentPattern(assignment) => self.found_in(&assignment.left),
        }
    }

    fn under(&mut self, key: String, pattern: &BindingPattern) -> bool {
        self.path.push(key);
        let found = self.found_in(pattern);
        if !found {
            self.path.pop();
        }
        found
    }
}

fn path_to(pattern: &BindingPattern, name: &str) -> Option<Vec<String>> {
    let mut search = Search { name, path: Vec::new() };
    search.found_in(pattern).then_some(search.path)
}

impl<'a> World<'_, 'a> {
    pub fn eval(&mut self, at: At<'_, 'a>, expression: &'a Expression<'a>) -> Thing<'a> {
        self.steps = self.steps.saturating_add(1);
        if at.depth > MAX_DEPTH || self.steps > MAX_STEPS {
            return Thing::Unknown("deep".to_string());
        }
        let inner = expression.get_inner_expression();
        match inner {
            Expression::Identifier(identifier) => self.name(at.deeper(), identifier),
            Expression::ThisExpression(this) => self.this(at.module, this.span),
            Expression::CallExpression(call) => self.called(at.deeper(), call),
            Expression::NewExpression(new) => self.made(at.deeper(), new),
            Expression::AwaitExpression(waited) => self.eval(at.deeper(), &waited.argument),
            Expression::StaticMemberExpression(_)
            | Expression::PrivateFieldExpression(_)
            | Expression::ChainExpression(_) => self.accessed(at, inner),
            Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::And => {
                self.either(at, logical)
            }
            _ => self.literal(at.module, inner),
        }
    }

    fn accessed(&mut self, at: At<'_, 'a>, expression: &'a Expression<'a>) -> Thing<'a> {
        let found = match expression {
            Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
            other => other.as_member_expression(),
        };
        let private = match expression {
            Expression::PrivateFieldExpression(member) => Some(member.field.name.as_str()),
            _ => None,
        };
        let Some(member) = found else {
            return Thing::Unknown("chain".to_string());
        };
        let object = self.eval(at.deeper(), member.object());
        let name = member.static_property_name().and_then(oxc_str::JSStr::as_str);
        self.member(at.deeper(), object, private.or(name).unwrap_or("[]"))
    }

    fn either(&mut self, at: At<'_, 'a>, logical: &'a LogicalExpression<'a>) -> Thing<'a> {
        let left = self.eval(at.deeper(), &logical.left);
        if matches!(left, Thing::Missing) {
            return self.eval(at.deeper(), &logical.right);
        }
        let fallback = logical.right.get_inner_expression();
        let right = self.eval(at.deeper(), &logical.right);
        match (fallback, self.client_of(&right)) {
            (Expression::NewExpression(_) | Expression::CallExpression(_), Some(_)) => right,
            _ => Thing::Unknown(format!("choice:{}:{}", at.module, logical.span.start)),
        }
    }

    fn literal(&mut self, module: usize, expression: &'a Expression<'a>) -> Thing<'a> {
        match expression {
            Expression::ObjectExpression(object) => Thing::Object(module, object),
            Expression::ArrowFunctionExpression(arrow) => {
                let this = self.this(module, arrow.span);
                Thing::Function(module, Callable::Arrow(arrow), Some(Rc::new(this)))
            }
            Expression::FunctionExpression(function) => Thing::Function(module, Callable::Declared(function), None),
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

    pub fn name(&mut self, at: At<'_, 'a>, id: &IdentifierReference) -> Thing<'a> {
        let current = self.module(at.module);
        let scoping = current.semantic.scoping();
        let symbol = id
            .reference_id
            .get()
            .and_then(|reference| scoping.get_reference(reference).symbol_id());
        let Some(symbol) = symbol else {
            return Thing::Unknown(id.name.to_string());
        };
        if let Some(bound) = at.env.get(&(at.module, symbol)) {
            return bound.clone();
        }
        if scoping.symbol_scope_id(symbol) == scoping.root_scope_id() && current.imports.contains_key(id.name.as_str())
        {
            return self.imported(at.module, id.name.as_str(), at.depth);
        }
        self.declared(at, symbol)
    }

    pub fn declared(&mut self, at: At<'_, 'a>, symbol: SymbolId) -> Thing<'a> {
        let current = self.module(at.module);
        let name = current.semantic.scoping().symbol_name(symbol).to_string();
        let node = current.semantic.scoping().symbol_declaration(symbol);
        let unknown = Thing::Unknown(format!("local:{}:{}:{name}", at.module, node.index()));
        match current.semantic.nodes().kind(node) {
            AstKind::VariableDeclarator(declarator) => self.variable(at, &name, declarator).unwrap_or(unknown),
            AstKind::FormalParameter(parameter) => self.parameter(at, &name, parameter).unwrap_or(unknown),
            AstKind::Function(function) => Thing::Function(at.module, Callable::Declared(function), None),
            AstKind::Class(class) => Thing::Class(at.module, class),
            _ => unknown,
        }
    }

    fn variable(&mut self, at: At<'_, 'a>, name: &str, declarator: &'a VariableDeclarator<'a>) -> Option<Thing<'a>> {
        let init = declarator.init.as_ref()?;
        if let Some(registry) = self.registry(at, name, init) {
            return Some(registry);
        }
        let path = path_to(&declarator.id, name)?;
        let start = self.eval(at.deeper(), init);
        Some(self.along(at, start, &path))
    }

    fn parameter(&mut self, at: At<'_, 'a>, name: &str, parameter: &'a FormalParameter<'a>) -> Option<Thing<'a>> {
        let path = path_to(&parameter.pattern, name)?;
        if let Some(injected) = self.injected(at, parameter) {
            return Some(self.along(at, injected, &path));
        }
        let start = match &parameter.initializer {
            Some(value) => self.eval(at.deeper(), value),
            None => Thing::Unknown(format!("param:{}:{}", at.module, parameter.span.start)),
        };
        Some(self.along(at, start, &path))
    }

    fn along(&mut self, at: At<'_, 'a>, start: Thing<'a>, path: &[String]) -> Thing<'a> {
        path.iter()
            .fold(start, |thing, key| self.member(at.deeper(), thing, key))
    }

    pub fn top(&mut self, module: usize, local: &str, depth: usize) -> Thing<'a> {
        use crate::typescript::value_flow::Top;
        let current = self.module(module);
        let empty = Env::new();
        let at = At {
            module,
            env: &empty,
            depth: depth + 1,
        };
        let unknown = Thing::Unknown(format!("top:{module}:{local}"));
        match current.tops.get(local) {
            Some(Top::Function(function)) => Thing::Function(module, Callable::Declared(function), None),
            Some(Top::Class(class)) => Thing::Class(module, class),
            Some(Top::Variable(declarator)) => {
                let mut ids = declarator.id.get_binding_identifiers().into_iter();
                let symbol = ids.find(|id| id.name == local).and_then(|id| id.symbol_id.get());
                symbol.map_or(unknown, |symbol| self.declared(at, symbol))
            }
            Some(Top::Expression(value)) => self.eval(at, value),
            None => unknown,
        }
    }

    pub fn imported(&mut self, module: usize, local: &str, depth: usize) -> Thing<'a> {
        let current = self.module(module);
        let Some(import) = current.imports.get(local).cloned() else {
            return Thing::Unknown(local.to_string());
        };
        let env = Env::new();
        let at = At {
            module,
            env: &env,
            depth,
        };
        self.required(at, &import.source, import.name.as_deref())
    }

    pub fn required(&mut self, at: At<'_, 'a>, source: &str, name: Option<&str>) -> Thing<'a> {
        let package = || Thing::Package(source.to_string(), name.unwrap_or("*").to_string());
        if at.depth > MAX_DEPTH {
            return package();
        }
        let Some(found) = self.project.follow(at.module, source) else {
            return package();
        };
        let mut parts = self.project.modules[found].path.components();
        if parts.any(|part| part.as_os_str() == "node_modules") {
            return package();
        }
        let Some(name) = name else {
            return Thing::Namespace(found);
        };
        match self.exported(found, name, at.depth) {
            Some(thing) => thing,
            None if name == "default" => Thing::Namespace(found),
            None => package(),
        }
    }

    pub fn exported(&mut self, module: usize, name: &str, depth: usize) -> Option<Thing<'a>> {
        use crate::typescript::value_flow::Exported;
        match self.project.find(module, name, 0) {
            Some(Exported::Here(at, local)) if local == "*" => Some(Thing::Namespace(at)),
            Some(Exported::Here(at, local)) => Some(self.top(at, &local, depth + 1)),
            _ => None,
        }
    }
}
