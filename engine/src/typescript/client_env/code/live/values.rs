//! What the value of a name depends on.
use super::super::super::apps::names::Source;
use super::super::module::Env;
use super::super::reads::{key_text, missing, parser};
use super::{Asked, Handed, Live, Want};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::{GetSpan, Span};

impl<'m, 'b> Live<'m, 'b> {
    fn object(&mut self, object: &'b ObjectExpression<'b>, want: &Want) {
        let Some(wanted) = want.members.first() else {
            return self.regions.push((object.span, true));
        };
        let rest = Want {
            members: want.members[1..].to_vec(),
            ..want.clone()
        };
        let mut spreads = Vec::new();
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) if key_text(&property.key).as_ref() == Some(wanted) => {
                    return self.value(&property.value, &rest);
                }
                ObjectPropertyKind::SpreadProperty(spread) => spreads.push(&spread.argument),
                _ => {}
            }
        }
        for spread in spreads {
            self.value(spread, want);
        }
    }

    /// What an expression that a name is set to depends on.
    pub(super) fn value(&mut self, expression: &'b Expression<'b>, want: &Want) {
        if matches!(want.asked.as_ref().map(|asked| &asked.handed), Some(Handed::Schema(_))) {
            return self.schema(expression, want);
        }
        if self.module.written(expression) == Some(Source::Process) {
            self.environment_member(want);
        }
        match expression.get_inner_expression() {
            Expression::ObjectExpression(object) => self.object(object, want),
            Expression::FunctionExpression(function) => self.function(function.span, &function.params, want),
            Expression::ArrowFunctionExpression(arrow) => self.function(arrow.span, &arrow.params, want),
            Expression::Identifier(identifier) => {
                if let Some(symbol) = self.module.symbol(identifier) {
                    self.symbol(symbol, want);
                }
            }
            Expression::CallExpression(call) if is_freeze(call) => {
                if let Some(frozen) = call.arguments.first().and_then(Argument::as_expression) {
                    self.value(frozen, want);
                }
            }
            Expression::NewExpression(new) => {
                for argument in new.arguments.iter().filter_map(Argument::as_expression) {
                    self.regions.push((argument.span(), true));
                }
                if let Expression::Identifier(class) = new.callee.get_inner_expression()
                    && let Some(symbol) = self.module.symbol(class)
                {
                    self.symbol(symbol, want);
                }
            }
            other => {
                self.regions.push((other.span(), true));
                self.of_class(other, want);
            }
        }
    }

    /// `const cart = Cart.shared` and `const cart = Cart.create()`: what is called on the name is called on the class.
    fn of_class(&mut self, expression: &'b Expression<'b>, want: &Want) {
        let given = match expression {
            Expression::CallExpression(call) => call.callee.get_inner_expression(),
            other => other,
        };
        if let Expression::StaticMemberExpression(member) = given
            && !want.members.is_empty()
            && let Expression::Identifier(class) = member.object.get_inner_expression()
            && let Some(symbol) = self.module.symbol(class)
            && matches!(self.module.declaration(symbol), AstKind::Class(_))
        {
            let members = [&[member.property.name.to_string()], want.members.as_slice()].concat();
            self.symbol(
                symbol,
                &Want {
                    members,
                    ..want.clone()
                },
            );
        }
    }

    /// The name stands for `process.env`, exported: a member read from it elsewhere finds nothing.
    fn environment_member(&mut self, want: &Want) {
        let (Some(name), Some((file, place))) = (want.members.first(), &want.reader) else {
            return;
        };
        let env = Env {
            source: Source::Process,
            is_emptied: true,
        };
        if let Some(kind) = missing(self.app, env, name) {
            self.add(file.clone(), *place, name.clone(), kind, env.source);
        }
    }

    /// The keys of `z.object({...})`, however it is extended.
    pub(super) fn schema(&mut self, expression: &'b Expression<'b>, want: &Want) {
        let Some(asked) = &want.asked else { return };
        let Handed::Schema(own) = &asked.handed else {
            return;
        };
        match expression.get_inner_expression() {
            Expression::ObjectExpression(_) => {
                self.report_environment(keys_of(expression), own, &asked.file, asked.place);
            }
            Expression::Identifier(identifier) => {
                if let Some(symbol) = self.module.symbol(identifier) {
                    self.symbol(symbol, want);
                }
            }
            Expression::CallExpression(call) => {
                if let Some(object) = parser(&call.callee) {
                    return self.schema(object, want);
                }
                if let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() {
                    let first = call.arguments.first().and_then(Argument::as_expression);
                    match member.property.name.as_str() {
                        "omit" => {
                            let own = own
                                .iter()
                                .cloned()
                                .chain(first.map(keys_of).unwrap_or_default())
                                .collect();
                            let asked = Some(Asked {
                                handed: Handed::Schema(own),
                                ..asked.clone()
                            });
                            return self.schema(&member.object, &Want { asked, ..want.clone() });
                        }
                        "pick" => {
                            let names = first.map(keys_of).unwrap_or_default();
                            return self.report_environment(names, own, &asked.file, asked.place);
                        }
                        _ => self.schema(&member.object, want),
                    }
                }
                for argument in call.arguments.iter().filter_map(Argument::as_expression) {
                    self.schema(argument, want);
                }
            }
            _ => {}
        }
    }

    /// The values that the function at `span` returns.
    pub(super) fn returned(&mut self, span: Span, want: &Want) {
        let module = self.module;
        let Some(function) = module
            .within(span)
            .find(|(_, kind)| kind.span() == span)
            .map(|(id, _)| id)
        else {
            return;
        };
        for (id, kind) in module.within(span) {
            match kind {
                AstKind::ReturnStatement(left) if module.function(id) == Some(function) => {
                    if let Some(argument) = &left.argument {
                        self.value(argument, want);
                    }
                }
                AstKind::ArrowFunctionExpression(arrow) if id == function => {
                    if let Some(expression) = arrow.body.as_expression() {
                        self.value(expression, want);
                    }
                }
                _ => {}
            }
        }
    }
}

fn keys_of(expression: &Expression) -> Vec<String> {
    let Expression::ObjectExpression(object) = expression.get_inner_expression() else {
        return Vec::new();
    };
    let keys = object.properties.iter().filter_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => key_text(&property.key),
        ObjectPropertyKind::SpreadProperty(_) => None,
    });
    keys.collect()
}

fn is_freeze(call: &CallExpression) -> bool {
    matches!(&call.callee, Expression::StaticMemberExpression(member) if member.property.name == "freeze")
}
