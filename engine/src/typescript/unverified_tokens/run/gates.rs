use crate::typescript::unverified_tokens::entries::{Answer, Runs, Step, Takes, names_signing_in};
use crate::typescript::unverified_tokens::judge::calls::ALWAYS;
use crate::typescript::unverified_tokens::judge::{Judge, Kind, request};
use crate::typescript::value_flow::{Function, Machine, Origin, Shape, Value};
use oxc_ast::ast::{Class, ClassElement, Expression, FormalParameter};
use oxc_span::GetSpan;

type Running<'m, 'a> = Machine<'m, 'a, Judge>;

fn parameter_name(parameter: &FormalParameter, at: usize) -> String {
    let id = parameter.pattern.get_binding_identifier();
    id.map_or_else(|| format!("argument{at}"), |id| id.name.to_string())
}

/// What the decorator of a NestJS parameter puts in it.
fn decorated<'a>(machine: &mut Running<'_, 'a>, module: usize, parameter: &'a FormalParameter<'a>) -> Value<'a> {
    let Some(one) = parameter.decorators.first() else {
        return Value::server();
    };
    let (callee, key) = match &one.expression {
        Expression::CallExpression(call) => {
            let key = match call.arguments.first() {
                Some(oxc_ast::ast::Argument::StringLiteral(key)) => key.value.as_str(),
                _ => None,
            };
            (&call.callee, key)
        }
        other => (other, None),
    };
    let Expression::Identifier(name) = callee else {
        return Value::server();
    };
    let part = match name.name.as_str() {
        "Body" => "body",
        "Query" | "Args" => "query",
        "Param" => "params",
        "Headers" => "headers",
        "Req" | "Request" | "Context" | "ConnectedSocket" => return request(),
        "MessageBody" => "body",
        _ => {
            let found = machine.evaluate_in(module, callee);
            return match found.shape {
                Shape::Function(module, function, _) => {
                    machine.invoke(module, function, None, &[Value::plain(), request()])
                }
                _ => Value::server(),
            };
        }
    };
    let mut path = format!("req.{part}");
    if let Some(key) = key {
        let key = if part == "headers" {
            key.to_lowercase()
        } else {
            key.to_string()
        };
        path = format!("{path}.{key}");
    }
    Value::caller(Origin::of(&path, name.name.as_str()))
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

fn call<'a>(
    machine: &mut Running<'_, 'a>,
    step: &Step<'a>,
    module: usize,
    function: Function<'a>,
    this: Option<Value<'a>>,
) -> Value<'a> {
    let given = arguments(machine, step, function);
    machine.invoke(module, function, this, &given)
}

/// Runs a method of a class, and says whether the class extends a guard that verifies.
fn method<'a>(
    machine: &mut Running<'_, 'a>,
    step: &Step<'a>,
    module: usize,
    class: &'a Class<'a>,
    names: &[&str],
) -> Option<Value<'a>> {
    if let Some(heritage) = &class.heritage {
        let found = machine.evaluate_in(module, &heritage.expression);
        if matches!(&found.shape, Shape::Foreign { source, .. } if &**source == ALWAYS) {
            machine.rules.verified.all = true;
        }
    }
    let instance = Value::shaped(Shape::Instance(module, class));
    let found = class.body.body.iter().find_map(|element| match element {
        ClassElement::MethodDefinition(method) => {
            let name = method.key.static_name()?;
            let wanted = names.iter().any(|wanted| name.as_str() == Some(*wanted));
            wanted.then(|| Function::Declared(&method.value))
        }
        _ => None,
    })?;
    Some(call(machine, step, module, found, Some(instance)))
}

fn text_of<'a>(machine: &Running<'_, 'a>, module: usize, expression: &Expression) -> &'a str {
    let text: &'a str = machine.project.modules[module].text;
    let span = expression.span();
    &text[span.start as usize..span.end as usize]
}

pub fn gate<'a>(machine: &mut Running<'_, 'a>, step: &Step<'a>) {
    let answered = match step.runs {
        Runs::Function(function) => Some(call(machine, step, step.module, function, None)),
        Runs::Method(class, _) => method(machine, step, step.module, class, &["canActivate", "intercept", "use"]),
        Runs::Value(expression) => {
            let found = machine.evaluate_in(step.module, expression);
            match found.shape {
                Shape::Function(module, function, this) => {
                    Some(call(machine, step, module, function, this.as_deref().cloned()))
                }
                Shape::Class(module, class) | Shape::Instance(module, class) => {
                    method(machine, step, module, class, &["canActivate", "intercept", "use"])
                }
                Shape::Foreign { source, .. } if &*source == ALWAYS => {
                    machine.rules.verified.all = true;
                    None
                }
                _ => {
                    if names_signing_in(text_of(machine, step.module, expression)) {
                        machine.rules.verified.all = true;
                    }
                    None
                }
            }
        }
    };
    if let Some(answer) = answered {
        machine.rules.trusted(&answer, Kind::LetsIn);
    }
}

pub fn main<'a>(machine: &mut Running<'_, 'a>, step: &Step<'a>, answer: Answer) {
    let found = match step.runs {
        Runs::Function(function) => Some(call(machine, step, step.module, function, None)),
        Runs::Method(class, Some(name)) => method(machine, step, step.module, class, &[name]),
        Runs::Method(..) => None,
        Runs::Value(expression) => {
            let found = machine.evaluate_in(step.module, expression);
            match found.shape {
                Shape::Function(module, function, this) => {
                    Some(call(machine, step, module, function, this.as_deref().cloned()))
                }
                _ => None,
            }
        }
    };
    if let Some(found) = found
        && answer == Answer::User
    {
        machine.rules.trusted(&found, Kind::User);
    }
}
