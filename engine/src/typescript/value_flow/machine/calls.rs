use super::builtins::union;
use super::{Call, Machine, Rules};
use crate::typescript::value_flow::{Place, Shape, Value};
use oxc_ast::ast::{Argument, CallExpression, Expression, NewExpression};
use oxc_span::GetSpan;

pub fn segments(callee: &Expression, found: &mut Vec<String>) {
    match callee.get_inner_expression() {
        Expression::Identifier(id) => found.push(id.name.to_string()),
        Expression::ThisExpression(_) => found.push("this".to_string()),
        Expression::StaticMemberExpression(member) => {
            segments(&member.object, found);
            found.push(member.property.name.to_string());
        }
        Expression::ComputedMemberExpression(member) => segments(&member.object, found),
        Expression::CallExpression(call) => segments(&call.callee, found),
        Expression::NewExpression(new) => segments(&new.callee, found),
        Expression::AwaitExpression(found_await) => segments(&found_await.argument, found),
        Expression::ChainExpression(chain) => {
            if let Some(member) = chain.expression.as_member_expression() {
                segments(member.object(), found);
                found.extend(
                    member
                        .static_property_name()
                        .and_then(oxc_str::JSStr::as_str)
                        .map(String::from),
                );
            } else if let oxc_ast::ast::ChainElement::CallExpression(call) = &chain.expression {
                segments(&call.callee, found);
            }
        }
        _ => {}
    }
}

fn is_decimal(source: &str, names: &[String]) -> bool {
    let library = ["decimal.js", "decimal.js-light", "big.js", "bignumber.js"].contains(&source);
    library || names.last().is_some_and(|name| name == "Decimal")
}

const WRITTEN_FORMS: [&str; 3] = ["toFixed", "toPrecision", "toString"];

fn reshapes(method: &str, call: &CallExpression) -> bool {
    let by_name = matches!(call.arguments.first(), Some(Argument::Identifier(_)));
    WRITTEN_FORMS.contains(&method) || (matches!(method, "map" | "flatMap") && by_name)
}

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    fn arguments(&mut self, list: &'a [Argument<'a>]) -> (Vec<Value<'a>>, Vec<Option<Place>>) {
        list.iter()
            .map(|argument| match argument {
                Argument::SpreadElement(spread) => (self.evaluate(&spread.argument).element(), None),
                other => match other.as_expression() {
                    Some(expression) => (self.evaluate(expression), self.written(expression.span())),
                    None => (Value::plain(), None),
                },
            })
            .unzip()
    }

    pub(super) fn call(&mut self, call: &'a CallExpression<'a>) -> Value<'a> {
        self.steps += 1;
        let mut names = Vec::new();
        segments(&call.callee, &mut names);
        let callee = call.callee.get_inner_expression();
        let member = callee.as_member_expression().or_else(|| match callee {
            Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
            _ => None,
        });
        let receiver = member.map(|member| self.evaluate(member.object()));
        let method = member.and_then(|member| member.static_property_name().and_then(oxc_str::JSStr::as_str));
        let function = match &receiver {
            Some(_) => Value::plain(),
            None => self.evaluate(&call.callee),
        };
        let (arguments, written) = self.arguments(&call.arguments);
        let site = Call {
            module: self.module,
            expression: call,
            segments: &names,
            receiver: receiver.as_ref(),
            arguments: &arguments,
            written: &written,
            function: &function,
            text: self.project.modules[self.module].text,
        };
        if let Some(found) = self.rules.call(&site) {
            self.callbacks(&arguments);
            return found;
        }
        let name = method
            .or_else(|| names.last().map(String::as_str))
            .unwrap_or_default()
            .to_string();
        self.follow_call(&site, callee, &name)
    }

    /// What a call answers that the rules leave to the machine.
    fn follow_call(&mut self, site: &Call<'_, 'a>, callee: &'a Expression<'a>, name: &str) -> Value<'a> {
        let call = site.expression;
        let handed = self.handed(call, site.arguments, site.written);
        let Some(receiver) = site.receiver else {
            let found = self.plain_call(site.function, name, call, site.arguments, &handed);
            return self.rules.returned(site, found);
        };
        let found = self.method(callee, receiver, name, site.arguments, &handed);
        let mut found = self.rules.returned(site, found);
        if self.written(call.span).is_some() && reshapes(name, call) && !receiver.reaching().is_empty() {
            found.rename_throughout(self.text(call.span));
        }
        found
    }

    fn handed(
        &self,
        call: &'a CallExpression<'a>,
        arguments: &[Value<'a>],
        written: &[Option<Place>],
    ) -> Vec<Value<'a>> {
        let inside = self.written(call.span).is_some();
        let mut handed = arguments.to_vec();
        if inside {
            for (value, place) in handed.iter_mut().zip(written) {
                if let Some(place) = place {
                    value.hand(*place);
                }
            }
        }
        handed
    }

    pub(super) fn run(&mut self, function: &Value<'a>, arguments: &[Value<'a>]) -> Option<Value<'a>> {
        let target = match &function.shape {
            Shape::Module(module) => self.module_default(*module)?,
            _ => function.clone(),
        };
        let Shape::Function(module, found, this) = &target.shape else {
            return None;
        };
        Some(self.invoke(*module, *found, this.as_deref().cloned(), arguments))
    }

    pub(super) fn callbacks(&mut self, arguments: &[Value<'a>]) {
        for argument in arguments {
            if matches!(argument.shape, Shape::Function(..)) {
                self.run(argument, &[]);
            }
        }
    }

    fn plain_call(
        &mut self,
        function: &Value<'a>,
        name: &str,
        call: &'a CallExpression<'a>,
        arguments: &[Value<'a>],
        handed: &[Value<'a>],
    ) -> Value<'a> {
        if let Some(found) = self.run(function, handed) {
            return found;
        }
        if matches!(call.callee.get_inner_expression(), Expression::Identifier(id) if id.name == "require")
            && let Some(Argument::StringLiteral(source)) = call.arguments.first()
        {
            let found = self
                .project
                .exported(self.module, source.value.as_str().unwrap_or_default(), None);
            return self.exported(found);
        }
        if let Some(found) = Self::global(name, arguments) {
            return found;
        }
        if let Shape::Foreign { source, .. } = &function.shape {
            if &**source == "stripe" {
                return function.clone();
            }
            if &**source == "zod" {
                return Value::shaped(Shape::Schema(Default::default()));
            }
        }
        self.rules.opaque(name, arguments);
        self.callbacks(arguments);
        match &function.shape {
            Shape::Foreign { source, .. } => Value::foreign(source, name),
            _ => Value::server(),
        }
    }

    pub(super) fn construct(&mut self, new: &'a NewExpression<'a>) -> Value<'a> {
        let mut names = Vec::new();
        segments(&new.callee, &mut names);
        let function = self.evaluate(&new.callee);
        let (arguments, _) = self.arguments(&new.arguments);
        self.rules.constructed(&function, &arguments);
        if names.last().is_some_and(|name| name == "Promise") {
            self.callbacks(&arguments);
        }
        match &function.shape {
            Shape::Class(module, class) => Value::shaped(Shape::Instance(*module, class)),
            Shape::Foreign { source, .. } if is_decimal(source, &names) => union(&arguments),
            Shape::Foreign { source, .. } => Value::foreign(source, &names.join(".")),
            _ => match names.last().map(String::as_str) {
                Some("URL" | "URLSearchParams") => arguments.into_iter().next().unwrap_or_default(),
                Some("Map" | "Set") => {
                    let given = arguments
                        .into_iter()
                        .next()
                        .unwrap_or_else(|| Value::list(Value::plain()));
                    let from_server = given.reaching().is_empty() && given.element().stored;
                    if from_server { Value::server() } else { given }
                }
                _ => {
                    let first = arguments
                        .into_iter()
                        .reduce(|one, other| one.with(&other))
                        .unwrap_or_default();
                    Value { stored: true, ..first }
                }
            },
        }
    }
}
