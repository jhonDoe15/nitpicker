//! The components of React that a file exports.
use crate::typescript::structure::shape::{Shape, inner};
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, CallExpression, Class, Declaration,
    ExportDefaultDeclarationKind, Expression, Function, FunctionBody, ReturnStatement, Statement, VariableDeclaration,
};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;
use oxc_syntax::scope::ScopeFlags;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

static COMPONENT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Z][A-Za-z0-9]*$").expect("a name"));
const COMPONENT_BASES: [&str; 2] = ["Component", "PureComponent"];
const COMPONENT_WRAPPERS: [&str; 2] = ["memo", "forwardRef"];

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    /// `None` for a default export without a name.
    pub name: Option<String>,
    pub line: usize,
}

enum Value<'a> {
    Expression(&'a Expression<'a>),
    Function(&'a Function<'a>),
    Class(&'a Class<'a>),
}

struct Declared<'a> {
    value: Option<Value<'a>>,
    start: u32,
}

fn is_jsx(expression: &Expression) -> bool {
    match inner(expression) {
        Expression::JSXElement(_) | Expression::JSXFragment(_) => true,
        Expression::ConditionalExpression(choice) => is_jsx(&choice.consequent) || is_jsx(&choice.alternate),
        Expression::LogicalExpression(choice) => is_jsx(&choice.left) || is_jsx(&choice.right),
        _ => false,
    }
}

/// Whether a `return` of a body gives JSX, those of the functions in it left out.
#[derive(Default)]
struct Returns {
    jsx: bool,
}

impl<'a> Visit<'a> for Returns {
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_return_statement(&mut self, returned: &ReturnStatement<'a>) {
        self.jsx |= returned.argument.as_ref().is_some_and(is_jsx);
    }
}

fn returns_jsx(body: &FunctionBody) -> bool {
    let mut returns = Returns::default();
    returns.visit_function_body(body);
    returns.jsx
}

/// The last name of `name` or `object.name`.
fn last_name<'a>(expression: &Expression<'a>) -> Option<&'a str> {
    match expression {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        _ => None,
    }
}

fn is_component_class(class: &Class) -> bool {
    let base = class
        .heritage
        .as_ref()
        .and_then(|heritage| last_name(&heritage.expression));
    base.is_some_and(|base| COMPONENT_BASES.contains(&base))
}

fn is_wrapped(call: &CallExpression) -> bool {
    last_name(&call.callee).is_some_and(|name| COMPONENT_WRAPPERS.contains(&name))
}

fn is_component(value: &Value) -> bool {
    match value {
        Value::Function(function) => function.body.as_ref().is_some_and(|body| returns_jsx(body)),
        Value::Class(class) => is_component_class(class),
        Value::Expression(expression) => match expression {
            Expression::FunctionExpression(function) => is_component(&Value::Function(function)),
            Expression::ClassExpression(class) => is_component_class(class),
            Expression::CallExpression(call) => is_wrapped(call),
            Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => returns_jsx(body),
                body => body.as_expression().is_some_and(is_jsx),
            },
            _ => false,
        },
    }
}

/// The component a default export names: `X`, or the first argument of `memo(X)`.
fn assigned<'a>(expression: &Expression<'a>) -> Option<&'a str> {
    match expression {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::CallExpression(call) => match call.arguments.first()? {
            Argument::Identifier(id) => Some(id.name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// What a module declares at its top level, and which of it leaves the module.
#[derive(Default)]
struct Exported<'a> {
    /// The last declaration of each name.
    declared: BTreeMap<&'a str, Declared<'a>>,
    names: BTreeSet<&'a str>,
    /// Where the first component without a name is exported as the default.
    anonymous: Option<u32>,
}

impl<'a> Exported<'a> {
    fn declare(&mut self, name: &'a str, declared: Declared<'a>, is_exported: bool) {
        self.declared.insert(name, declared);
        if is_exported {
            self.names.insert(name);
        }
    }

    fn variables(&mut self, variables: &'a VariableDeclaration<'a>, is_exported: bool) {
        for declarator in &variables.declarations {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                continue;
            };
            let declared = Declared {
                value: declarator.init.as_ref().map(Value::Expression),
                start: declarator.span.start,
            };
            self.declare(id.name.as_str(), declared, is_exported);
        }
    }

    fn function(&mut self, function: &'a Function<'a>, start: u32, is_exported: bool) {
        if let Some(id) = &function.id {
            let value = Some(Value::Function(function));
            self.declare(id.name.as_str(), Declared { value, start }, is_exported);
        }
    }

    fn class(&mut self, class: &'a Class<'a>, start: u32, is_exported: bool) {
        if let Some(id) = &class.id {
            let decorated = class.decorators.iter().map(|decorator| decorator.span.start);
            let start = decorated.fold(start, u32::min);
            let value = Some(Value::Class(class));
            self.declare(id.name.as_str(), Declared { value, start }, is_exported);
        }
    }

    fn assign(&mut self, expression: &'a Expression<'a>, start: u32) {
        match assigned(expression) {
            Some(name) => {
                self.names.insert(name);
            }
            None if is_component(&Value::Expression(expression)) => {
                self.anonymous.get_or_insert(start);
            }
            None => {}
        }
    }

    fn read(&mut self, statement: &'a Statement<'a>) {
        let start = statement.span().start;
        match statement {
            Statement::VariableDeclaration(variables) => self.variables(variables, false),
            Statement::FunctionDeclaration(function) => self.function(function, start, false),
            Statement::ClassDeclaration(class) => self.class(class, start, false),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(variables) => self.variables(variables, true),
                Declaration::FunctionDeclaration(function) => self.function(function, start, true),
                Declaration::ClassDeclaration(class) => self.class(class, start, true),
                _ => {}
            },
            Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(function) => self.function(function, start, true),
                ExportDefaultDeclarationKind::ClassDeclaration(class) => self.class(class, start, true),
                other => {
                    if let Some(expression) = other.as_expression() {
                        self.assign(expression, start);
                    }
                }
            },
            Statement::TSExportAssignment(export) => self.assign(&export.expression, start),
            Statement::ExportNamedDeclaration(export) => {
                self.names.extend(
                    export
                        .specifiers
                        .iter()
                        .map(|specifier| specifier.local.name().as_str()),
                );
            }
            _ => {}
        }
    }
}

/// The components by name, then the default export without one.
pub fn components(shape: &Shape) -> Vec<Component> {
    let mut exported = Exported::default();
    for statement in &shape.file.program.body {
        exported.read(statement);
    }
    let line = |start| shape.file.lines.line(start) as usize;
    let named = exported.names.iter().filter(|name| COMPONENT_NAME.is_match(name));
    let named = named.filter_map(|name| {
        let declared = exported.declared.get(name)?;
        declared.value.as_ref().filter(|value| is_component(value))?;
        Some(Component {
            name: Some(name.to_string()),
            line: line(declared.start),
        })
    });
    let anonymous = exported.anonymous.map(|start| Component {
        name: None,
        line: line(start),
    });
    named.chain(anonymous).collect()
}
