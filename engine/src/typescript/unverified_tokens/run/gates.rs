use crate::typescript::unverified_tokens::entries::{Answer, Runs, Step, Takes, names_signing_in};
use crate::typescript::unverified_tokens::judge::calls::ALWAYS;
use crate::typescript::unverified_tokens::judge::{Judge, Kind, request};
use crate::typescript::value_flow::{Function, Machine, Origin, Shape, Value, parameter_name};
use oxc_ast::ast::{Argument, Class, ClassElement, Expression, FormalParameter};
use oxc_span::GetSpan;

type Running<'m, 'a> = Machine<'m, 'a, Judge>;

/// What a decorator of a NestJS parameter is written as, and the key it names.
fn named<'a>(decorator: &'a Expression<'a>) -> (&'a Expression<'a>, Option<&'a str>) {
    let Expression::CallExpression(call) = decorator else {
        return (decorator, None);
    };
    let key = match call.arguments.first() {
        Some(Argument::StringLiteral(key)) => key.value.as_str(),
        _ => None,
    };
    (&call.callee, key)
}

/// What a decorator of the project puts in its parameter.
fn own_decorator<'a>(machine: &mut Running<'_, 'a>, module: usize, callee: &'a Expression<'a>) -> Value<'a> {
    let found = machine.evaluate_in(module, callee);
    match found.shape {
        Shape::Function(module, function, _) => machine.invoke(module, function, None, &[Value::plain(), request()]),
        _ => Value::server(),
    }
}

/// The part of the request that the decorator, a name of NestJS, reads.
fn read_by<'a>(part: &str, key: Option<&str>, name: &str) -> Value<'a> {
    let mut path = format!("req.{part}");
    if let Some(key) = key {
        let key = if part == "headers" {
            key.to_lowercase()
        } else {
            key.to_string()
        };
        path = format!("{path}.{key}");
    }
    Value::caller(Origin::of(&path, name))
}

/// What the decorator of a NestJS parameter puts in it.
fn decorated<'a>(machine: &mut Running<'_, 'a>, module: usize, parameter: &'a FormalParameter<'a>) -> Value<'a> {
    let Some(one) = parameter.decorators.first() else {
        return Value::server();
    };
    let (callee, key) = named(&one.expression);
    let Expression::Identifier(name) = callee else {
        return Value::server();
    };
    let part = match name.name.as_str() {
        "Body" | "MessageBody" => "body",
        "Query" | "Args" => "query",
        "Param" => "params",
        "Headers" => "headers",
        "Req" | "Request" | "Context" | "ConnectedSocket" => return request(),
        _ => return own_decorator(machine, module, callee),
    };
    read_by(part, key, name.name.as_str())
}

fn arguments<'a>(machine: &mut Running<'_, 'a>, step: &Step<'a>, function: Function<'a>) -> Vec<Value<'a>> {
    let parameters = &function.parameters().items;
    let mut found = Vec::new();
    for (at, parameter) in parameters.iter().enumerate() {
        found.push(match step.takes {
            Takes::Request if at == 0 => request(),
            Takes::Request => Value::plain(),
            Takes::Connection => request(),
            Takes::Caller => {
                let name = parameter_name(parameter, at);
                Value::caller(Origin::of(&format!("args.{name}"), &name))
            }
            Takes::Decorated if parameter.decorators.is_empty() => request(),
            Takes::Decorated => decorated(machine, step.module, parameter),
        });
    }
    found
}

/// A function to run, and what it runs on.
struct Callee<'a> {
    module: usize,
    function: Function<'a>,
    this: Option<Value<'a>>,
}

fn call<'a>(machine: &mut Running<'_, 'a>, step: &Step<'a>, callee: Callee<'a>) -> Value<'a> {
    let given = arguments(machine, step, callee.function);
    machine.invoke(callee.module, callee.function, callee.this, &given)
}

/// Verifies every token when what is run is a guard that verifies, or extends one.
fn verifies_always(machine: &mut Running, found: &Value) -> bool {
    let always = matches!(&found.shape, Shape::Foreign { source, .. } if &**source == ALWAYS);
    machine.rules.verified.all |= always;
    always
}

/// A class of a module.
type ClassOf<'a> = (usize, &'a Class<'a>);

/// Runs the first of `names` that a class has.
fn method<'a>(
    machine: &mut Running<'_, 'a>,
    step: &Step<'a>,
    (of, names): (ClassOf<'a>, &[&str]),
) -> Option<Value<'a>> {
    let (module, class) = of;
    if let Some(heritage) = &class.heritage {
        let found = machine.evaluate_in(module, &heritage.expression);
        verifies_always(machine, &found);
    }
    let found = class.body.body.iter().find_map(|element| match element {
        ClassElement::MethodDefinition(method) => {
            let name = method.key.static_name()?;
            let wanted = names.iter().any(|wanted| name.as_str() == Some(*wanted));
            wanted.then(|| Function::Declared(&method.value))
        }
        _ => None,
    })?;
    let this = Some(Value::shaped(Shape::Instance(module, class)));
    let callee = Callee {
        module,
        function: found,
        this,
    };
    Some(call(machine, step, callee))
}

/// Runs what a step names, when it is a function.
fn function<'a>(machine: &mut Running<'_, 'a>, step: &Step<'a>, found: &Value<'a>) -> Option<Value<'a>> {
    let Shape::Function(module, function, this) = &found.shape else {
        return None;
    };
    let callee = Callee {
        module: *module,
        function: *function,
        this: this.as_deref().cloned(),
    };
    Some(call(machine, step, callee))
}

fn text_of<'a>(machine: &Running<'_, 'a>, module: usize, expression: &Expression) -> &'a str {
    let text: &'a str = machine.project.modules[module].text;
    let span = expression.span();
    &text[span.start as usize..span.end as usize]
}

const GATE_METHODS: [&str; 3] = ["canActivate", "intercept", "use"];

/// Runs a gate that is written as a value: a function, a class, or something that cannot be read.
fn written_gate<'a>(
    machine: &mut Running<'_, 'a>,
    step: &Step<'a>,
    expression: &'a Expression<'a>,
) -> Option<Value<'a>> {
    let found = machine.evaluate_in(step.module, expression);
    match found.shape {
        Shape::Function(..) => function(machine, step, &found),
        Shape::Class(module, class) | Shape::Instance(module, class) => {
            method(machine, step, ((module, class), &GATE_METHODS))
        }
        _ => {
            let unread = !verifies_always(machine, &found);
            if unread && names_signing_in(text_of(machine, step.module, expression)) {
                machine.rules.verified.all = true;
            }
            None
        }
    }
}

fn declared<'a>(machine: &mut Running<'_, 'a>, step: &Step<'a>, function: Function<'a>) -> Value<'a> {
    let callee = Callee {
        module: step.module,
        function,
        this: None,
    };
    call(machine, step, callee)
}

pub fn gate<'a>(machine: &mut Running<'_, 'a>, step: &Step<'a>) {
    let answered = match step.runs {
        Runs::Function(function) => Some(declared(machine, step, function)),
        Runs::Method(class, _) => method(machine, step, ((step.module, class), &GATE_METHODS)),
        Runs::Value(expression) => written_gate(machine, step, expression),
    };
    if let Some(answer) = answered {
        machine.rules.trusted(&answer, Kind::LetsIn);
    }
}

pub fn main<'a>(machine: &mut Running<'_, 'a>, step: &Step<'a>, answer: Answer) {
    let found = match step.runs {
        Runs::Function(function) => Some(declared(machine, step, function)),
        Runs::Method(class, Some(name)) => method(machine, step, ((step.module, class), &[name])),
        Runs::Method(..) => None,
        Runs::Value(expression) => {
            let found = machine.evaluate_in(step.module, expression);
            function(machine, step, &found)
        }
    };
    if let Some(found) = found
        && answer == Answer::User
    {
        machine.rules.trusted(&found, Kind::User);
    }
}
