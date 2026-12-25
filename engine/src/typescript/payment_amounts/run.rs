use super::entries::{Entries, Handler, Kind, Route, decorator_name};
use super::judge::{Finding, Judge};
use super::words;
use crate::typescript::support::words::words as split;
use crate::typescript::value_flow::{Field, Machine, Object, Origin, Project, Shape, Value, key_name, segments};
use oxc_ast::ast::{Argument, ClassElement, Expression, FormalParameter};

struct Gate<'a> {
    module: usize,
    expression: &'a Expression<'a>,
}

fn strings<'a>(expression: &'a Expression<'a>, found: &mut Vec<String>) {
    let Expression::CallExpression(call) = expression else {
        return;
    };
    for argument in &call.arguments {
        if let Argument::StringLiteral(text) = argument {
            found.extend(text.value.as_str().map(String::from));
        }
    }
    strings(&call.callee, found);
}

fn words_of_gate(expression: &Expression) -> Vec<String> {
    let mut found = Vec::new();
    segments(expression, &mut found);
    if let Expression::StringLiteral(text) = expression {
        found.extend(text.value.as_str().map(String::from));
    }
    strings(expression, &mut found);
    found
}

fn admits_a_role(expression: &Expression) -> bool {
    words_of_gate(expression)
        .iter()
        .any(|word| words::is_role(word) || words::names_a_permission(word))
}

fn is_router(expression: &Expression) -> bool {
    let names = words_of_gate(expression);
    names
        .iter()
        .flat_map(|name| split(name))
        .any(|word| matches!(word.as_str(), "router" | "routes"))
}

pub fn applying<'e, 'a>(entries: &'e Entries<'a>, routes: &[&'e Route<'a>]) -> Vec<&'e Route<'a>> {
    let mut found = routes.to_vec();
    for mount in &entries.mounts {
        let covers = routes.iter().any(|route| {
            let same = route.module == mount.module && route.router == mount.router;
            let under = |prefix: &String| {
                route
                    .path
                    .as_ref()
                    .is_some_and(|path| path.starts_with(prefix.as_str()))
            };
            (same && mount.path.as_ref().is_none_or(under)) || mount.mounted.contains(&route.module)
        });
        if covers {
            found.push(mount);
        }
    }
    found
}

fn parameter_names(parameter: &FormalParameter, at: usize) -> String {
    let id = parameter.pattern.get_binding_identifier();
    id.map_or_else(|| format!("argument{at}"), |id| id.name.to_string())
}

fn decorated<'a>(parameter: &FormalParameter<'a>, at: usize) -> Value<'a> {
    for one in &parameter.decorators {
        let root = match decorator_name(&one.expression) {
            Some("Body") => "body",
            Some("Query") => "query",
            Some("Param") => "params",
            _ => continue,
        };
        let key = match &one.expression {
            Expression::CallExpression(call) => match call.arguments.first() {
                Some(Argument::StringLiteral(key)) => key.value.as_str(),
                _ => None,
            },
            _ => None,
        };
        let path = key.map_or_else(|| root.to_string(), |key| format!("{root}.{key}"));
        return Value::caller(Origin::of(&path, &parameter_names(parameter, at)));
    }
    Value::server()
}

fn arguments<'a>(handler: &Handler<'a>) -> Vec<Value<'a>> {
    let parameters = &handler.function.parameters().items;
    let each = |at: usize, parameter: &FormalParameter<'a>| match handler.kind {
        Kind::Request if at == 0 => Value::shaped(Shape::Request(None)),
        Kind::Caller => {
            let name = parameter_names(parameter, at);
            Value::caller(Origin::of(&name, &name))
        }
        Kind::Nest => decorated(parameter, at),
        Kind::Procedure if at == 0 => {
            let mut object = Object::default();
            let input = Value::caller(Origin::of("input", "input"));
            object.fields.insert(
                "input".to_string(),
                Field {
                    value: input,
                    written: None,
                },
            );
            object.rest = Some(Value::server());
            Value::object(object)
        }
        _ => Value::server(),
    };
    parameters
        .iter()
        .enumerate()
        .map(|(at, parameter)| each(at, parameter))
        .collect()
}

fn restrict_bodies<'a>(machine: &mut Machine<'_, 'a, Judge>, handler: &Handler<'a>) {
    if handler.kind != Kind::Nest {
        return;
    }
    for (at, parameter) in handler.function.parameters().items.iter().enumerate() {
        let body = decorated(parameter, at);
        let (Some(origin), Some(annotation)) = (body.origins.first(), &parameter.type_annotation) else {
            continue;
        };
        let found = machine.of_type(handler.module, &annotation.type_annotation);
        let (Shape::Instance(_, class) | Shape::Class(_, class)) = found.shape else {
            continue;
        };
        for element in &class.body.body {
            let ClassElement::PropertyDefinition(property) = element else {
                continue;
            };
            let written = property
                .decorators
                .iter()
                .any(|one| matches!(decorator_name(&one.expression), Some("IsIn" | "IsEnum" | "Equals")));
            let Some(key) = key_name(&property.key) else {
                continue;
            };
            if written {
                machine.restrict(&format!("{}.{key}", origin.path));
            }
        }
    }
}

fn pass_through<'a>(machine: &mut Machine<'_, 'a, Judge>, gate: &Gate<'a>, given: &[Value<'a>]) -> bool {
    if admits_a_role(gate.expression) {
        return false;
    }
    let names = words_of_gate(gate.expression);
    if names.iter().any(|name| name == "zValidator") {
        if let Expression::CallExpression(call) = gate.expression
            && let Some(schema) = call.arguments.get(1).and_then(Argument::as_expression)
        {
            let Shape::Schema(schema) = machine.evaluate_in(gate.module, schema).shape else {
                return false;
            };
            let body = Value::caller(Origin::of("body", "body"));
            machine.apply(&body, &schema);
        }
        return true;
    }
    let about_price = names.iter().any(|name| words::is_about_the_price(name));
    let found = machine.evaluate_in(gate.module, gate.expression);
    match found.shape {
        Shape::Function(module, function, this) => {
            machine.invoke(module, function, this.as_deref().cloned(), given);
            true
        }
        _ => !about_price,
    }
}

pub fn handler<'a>(
    project: &mut Project<'a>,
    entries: &Entries<'a>,
    handler: &Handler<'a>,
    routes: &[&Route<'a>],
    relative: &str,
) -> Vec<Finding> {
    let routes = applying(entries, routes);
    let mut said: Vec<&str> = vec![relative];
    said.extend(handler.names.iter().map(String::as_str));
    said.extend(routes.iter().filter_map(|route| route.path.as_deref()));
    if said
        .iter()
        .any(|text| words::lets_the_buyer_choose(text) || words::is_role(text) || words::writes_an_invoice(text))
        || handler.decorators.iter().any(|decorator| admits_a_role(decorator))
    {
        return Vec::new();
    }
    let frame = (handler.module, handler.function.span());
    let mut judge = Judge::new(frame);
    let given = arguments(handler);
    let mut gates: Vec<Gate<'a>> = handler
        .gates
        .iter()
        .map(|expression| Gate {
            module: handler.module,
            expression,
        })
        .collect();
    for route in &routes {
        let guards = route.gates.iter().filter(|expression| !is_router(expression));
        gates.extend(guards.map(|expression| Gate {
            module: route.module,
            expression,
        }));
    }
    let mut machine = Machine::new(project, &mut judge, frame);
    let mut open = true;
    for gate in &gates {
        open &= pass_through(&mut machine, gate, &given);
    }
    if !open {
        return Vec::new();
    }
    let input = match handler.kind {
        Kind::Procedure => "input",
        _ => "argument0.parsedInput",
    };
    for schema in &handler.schemas {
        let Shape::Schema(schema) = machine.evaluate_in(handler.module, schema).shape else {
            return Vec::new();
        };
        machine.apply(&Value::caller(Origin::of(input, input)), &schema);
    }
    restrict_bodies(&mut machine, handler);
    let this = handler
        .class
        .map(|class| Value::shaped(Shape::Instance(handler.module, class)));
    machine.invoke(handler.module, handler.function, this, &given);
    judge.findings()
}
