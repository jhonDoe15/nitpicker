//! NestJS: the handlers of controllers, resolvers and gateways, and the guards and interceptors around them.
use super::{Chain, Runs, Sources, Step, Takes, names_signing_in};
use crate::typescript::value_flow::{Machine, Value};
use crate::typescript::value_flow::{Module, Project, Shape, key_name};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Class, ClassElement, Decorator, Expression, MethodDefinition, ObjectPropertyKind};

const HANDLING: [&str; 11] = [
    "Get",
    "Post",
    "Put",
    "Patch",
    "Delete",
    "All",
    "Head",
    "Options",
    "Query",
    "Mutation",
    "SubscribeMessage",
];
const CONTROLLERS: [&str; 3] = ["Controller", "Resolver", "WebSocketGateway"];
const PLAIN: [&str; 4] = ["UseGuards", "UseInterceptors", "HttpCode", "Header"];
const OPEN: [&str; 4] = ["Public", "SkipAuth", "AllowAnonymous", "NoAuth"];

pub fn decorator_name<'a>(expression: &'a Expression<'a>) -> Option<&'a str> {
    match expression {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::CallExpression(call) => decorator_name(&call.callee),
        _ => None,
    }
}

fn step<'a>(module: usize, expression: &'a Expression<'a>) -> Step<'a> {
    Step {
        module,
        runs: Runs::Value(expression),
        takes: Takes::Request,
    }
}

/// The guards and interceptors named by the `@UseGuards` of a class or a method.
fn used<'a>(module: usize, decorators: &'a [Decorator<'a>]) -> Vec<Step<'a>> {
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

/// Guards and interceptors of the whole application.
fn global<'a>(module: usize, source: &Module<'a>, found: &mut Vec<Step<'a>>) {
    for node in source.semantic.nodes().iter() {
        match node.kind() {
            AstKind::CallExpression(call) => {
                let Some(member) = call.callee.as_member_expression() else {
                    continue;
                };
                let method = member.static_property_name().and_then(oxc_str::JSStr::as_str);
                if matches!(method, Some("useGlobalGuards" | "useGlobalInterceptors" | "apply")) {
                    let named = call.arguments.iter().filter_map(Argument::as_expression);
                    found.extend(named.map(|expression| step(module, expression)));
                }
            }
            AstKind::ObjectExpression(object) => {
                let properties = object.properties.iter().filter_map(|property| match property {
                    ObjectPropertyKind::ObjectProperty(property) => Some(property),
                    _ => None,
                });
                let mut token = None;
                let mut class = None;
                for property in properties {
                    match key_name(&property.key).as_deref() {
                        Some("provide") => token = decorator_name(&property.value),
                        Some("useClass") => class = Some(&property.value),
                        _ => {}
                    }
                }
                if matches!(token, Some("APP_GUARD" | "APP_INTERCEPTOR")) {
                    found.extend(class.map(|class| step(module, class)));
                }
            }
            _ => {}
        }
    }
}

/// Whether the guard lets a handler pass that says it is open.
/// The text of the class that a guard of the application is.
fn guard_text<'a>(project: &mut Project<'a>, gate: &Step<'a>) -> Option<&'a str> {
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
fn skips_open<'a>(project: &mut Project<'a>, gate: &Step<'a>) -> bool {
    guard_text(project, gate).is_some_and(|body| body.contains("ublic") || body.contains("PUBLIC"))
}

/// Whether nothing on the handler or its class is a decorator that NestJS does not have.
fn is_unmarked(decorators: &[Decorator]) -> bool {
    decorators.iter().all(|one| {
        decorator_name(&one.expression)
            .is_some_and(|name| HANDLING.contains(&name) || CONTROLLERS.contains(&name) || PLAIN.contains(&name))
    })
}

/// Whether the guard lets every handler pass that asks for no role.
fn skips_unmarked(body: &str) -> bool {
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

fn handles(method: &MethodDefinition) -> bool {
    let decorated = method
        .decorators
        .iter()
        .any(|one| decorator_name(&one.expression).is_some_and(|name| HANDLING.contains(&name)));
    decorated || key_name(&method.key).as_deref() == Some("handleConnection")
}

fn is_open(decorators: &[Decorator]) -> bool {
    decorators
        .iter()
        .any(|one| decorator_name(&one.expression).is_some_and(|name| OPEN.contains(&name)))
}

/// A decorator of the project or of a package that signs callers in, which is not read.
fn signs_in(decorators: &[Decorator]) -> bool {
    decorators.iter().any(|one| {
        decorator_name(&one.expression).is_some_and(|name| {
            let lowered = name.to_lowercase();
            name != "UseGuards"
                && ["auth", "protected", "secure"]
                    .iter()
                    .any(|word| lowered.contains(word))
                && names_signing_in(name)
        })
    })
}

struct Controller<'a> {
    module: usize,
    class: &'a Class<'a>,
}

pub fn chains<'a>(project: &mut Project<'a>, sources: &Sources<'a>) -> Vec<Chain<'a>> {
    let mut controllers = Vec::new();
    let mut everywhere = Vec::new();
    for (module, source, _) in sources {
        for node in source.semantic.nodes().iter() {
            if let AstKind::Class(class) = node.kind()
                && class
                    .decorators
                    .iter()
                    .any(|one| decorator_name(&one.expression).is_some_and(|name| CONTROLLERS.contains(&name)))
            {
                controllers.push(Controller { module: *module, class });
            }
        }
    }
    if controllers.is_empty() {
        return Vec::new();
    }
    for (module, source, _) in sources {
        global(*module, source, &mut everywhere);
    }
    let skipped: Vec<bool> = everywhere.iter().map(|gate| skips_open(project, gate)).collect();
    let mut chains = Vec::new();
    for Controller { module, class } in controllers {
        for element in &class.body.body {
            let ClassElement::MethodDefinition(method) = element else {
                continue;
            };
            if !handles(method) {
                continue;
            }
            let Some(name) = method
                .key
                .static_name()
                .and_then(|name| name.as_str().map(String::from))
            else {
                continue;
            };
            let open = is_open(&method.decorators) || is_open(&class.decorators);
            let connects = name == "handleConnection";
            let mut chain = Chain::of(Step {
                module,
                runs: Runs::Method(class, method.key.name_in(project.modules[module].text)),
                takes: Takes::Decorated,
            });
            if !connects {
                let global = everywhere.iter().zip(&skipped).filter(|(_, skips)| !(open && **skips));
                chain.gates.extend(global.map(|(gate, _)| *gate));
                chain.gates.extend(used(module, &class.decorators));
                chain.gates.extend(used(module, &method.decorators));
            }
            if open {
                let mut kept = Vec::new();
                for gate in std::mem::take(&mut chain.gates) {
                    if !skips_open(project, &gate) {
                        kept.push(gate);
                    }
                }
                chain.gates = kept;
            }
            if is_unmarked(&method.decorators) && is_unmarked(&class.decorators) {
                let mut kept = Vec::new();
                for gate in std::mem::take(&mut chain.gates) {
                    if !guard_text(project, &gate).is_some_and(skips_unmarked) {
                        kept.push(gate);
                    }
                }
                chain.gates = kept;
            }
            chain.unreadable = signs_in(&class.decorators) || signs_in(&method.decorators);
            chains.push(chain);
        }
    }
    chains
}

trait Named<'a> {
    fn name_in(&self, text: &'a str) -> Option<&'a str>;
}

impl<'a> Named<'a> for oxc_ast::ast::PropertyKey<'_> {
    fn name_in(&self, text: &'a str) -> Option<&'a str> {
        use oxc_span::GetSpan;
        let span = self.span();
        Some(&text[span.start as usize..span.end as usize])
    }
}
