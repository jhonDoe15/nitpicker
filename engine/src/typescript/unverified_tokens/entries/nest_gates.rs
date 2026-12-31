//! The guards and interceptors of NestJS: which run, and which let a handler pass.
use super::nest::{CONTROLLERS, HANDLING};
use super::{Runs, Sources, Step, Takes};
use crate::typescript::value_flow::{Machine, Module, Project, Shape, Value, decorator_name, key_name};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Decorator, Expression, ObjectExpression, ObjectPropertyKind};

const PLAIN: [&str; 4] = ["UseGuards", "UseInterceptors", "HttpCode", "Header"];

fn step<'a>(module: usize, expression: &'a Expression<'a>) -> Step<'a> {
    Step {
        module,
        runs: Runs::Value(expression),
        takes: Takes::Request,
    }
}

/// The guards and interceptors named by the `@UseGuards` of a class or a method.
pub fn used<'a>(module: usize, decorators: &'a [Decorator<'a>]) -> Vec<Step<'a>> {
    let mut found = Vec::new();
    for decorator in decorators {
        let Expression::CallExpression(call) = &decorator.expression else {
            continue;
        };
        if matches!(decorator_name(&call.callee), Some("UseGuards" | "UseInterceptors")) {
            let named = call.arguments.iter().filter_map(Argument::as_expression);
            found.extend(named.map(|expression| step(module, expression)));
        }
    }
    found
}

/// What a call hands to the whole application.
fn globally_used<'a>(module: usize, call: &'a CallExpression<'a>) -> Vec<Step<'a>> {
    let Some(member) = call.callee.as_member_expression() else {
        return Vec::new();
    };
    let method = member.static_property_name().and_then(oxc_str::JSStr::as_str);
    if !matches!(method, Some("useGlobalGuards" | "useGlobalInterceptors" | "apply")) {
        return Vec::new();
    }
    let named = call.arguments.iter().filter_map(Argument::as_expression);
    named.map(|expression| step(module, expression)).collect()
}

/// The class that a provider registers as a guard or interceptor of the application.
fn provided<'a>(module: usize, object: &'a ObjectExpression<'a>) -> Option<Step<'a>> {
    let mut token = None;
    let mut class = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        match key_name(&property.key).as_deref() {
            Some("provide") => token = decorator_name(&property.value),
            Some("useClass") => class = Some(&property.value),
            _ => {}
        }
    }
    let global = matches!(token, Some("APP_GUARD" | "APP_INTERCEPTOR"));
    class.filter(|_| global).map(|class| step(module, class))
}

fn registered_by<'a>(module: usize, source: &Module<'a>) -> impl Iterator<Item = Step<'a>> {
    source.semantic.nodes().iter().flat_map(move |node| match node.kind() {
        AstKind::CallExpression(call) => globally_used(module, call),
        AstKind::ObjectExpression(object) => provided(module, object).into_iter().collect(),
        _ => Vec::new(),
    })
}

/// Guards and interceptors of the whole application.
pub fn application<'a>(sources: &Sources<'a>) -> Vec<Step<'a>> {
    let found = sources
        .iter()
        .flat_map(|(module, source, _)| registered_by(*module, source));
    found.collect()
}

/// The text of the class that a guard of the application is.
pub fn guard_text<'a>(project: &mut Project<'a>, gate: &Step<'a>) -> Option<&'a str> {
    let Runs::Value(expression) = gate.runs else {
        return None;
    };
    let mut rules = Silent;
    let frame = (gate.module, oxc_ast::ast::Span::default());
    let found = Machine::new(project, &mut rules, frame).evaluate_in(gate.module, expression);
    let Shape::Class(module, class) = found.shape else {
        return None;
    };
    let text: &'a str = project.modules[module].text;
    let body = &text[class.span.start as usize..class.span.end as usize];
    body.contains("reflector.").then_some(body)
}

/// Whether the guard lets a handler pass that says it is open.
pub fn skips_open<'a>(project: &mut Project<'a>, gate: &Step<'a>) -> bool {
    guard_text(project, gate).is_some_and(|body| body.contains("ublic") || body.contains("PUBLIC"))
}

/// Whether nothing on the handler or its class is a decorator that NestJS does not have.
pub fn is_unmarked(decorators: &[Decorator]) -> bool {
    decorators.iter().all(|one| {
        decorator_name(&one.expression)
            .is_some_and(|name| HANDLING.contains(&name) || CONTROLLERS.contains(&name) || PLAIN.contains(&name))
    })
}

/// Whether the guard lets every handler pass that asks for no role.
pub fn skips_unmarked(body: &str) -> bool {
    body.split("if (!").skip(1).any(|rest| {
        let (test, then) = rest.split_once(')').unwrap_or((rest, ""));
        let name = test.to_lowercase();
        let asked = ["role", "permission", "scope", "abilit"]
            .iter()
            .any(|word| name.contains(word));
        asked && then.trim_start_matches([' ', '{', '\n']).starts_with("return true")
    })
}

struct Silent;

impl<'a> crate::typescript::value_flow::Rules<'a> for Silent {
    fn call(&mut self, _call: &crate::typescript::value_flow::Call<'_, 'a>) -> Option<Value<'a>> {
        None
    }
    fn opaque(&mut self, _name: &str, _arguments: &[Value<'a>]) {}
    fn compare(&mut self, _equality: bool, _left: &Value<'a>, _right: &Value<'a>) {}
    fn read(&mut self, _key: &str, _from_caller: bool) {}
    fn limit(&mut self) {}
}
