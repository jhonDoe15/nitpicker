//! What a call, a constructor or a function makes of a value.
use super::made::{Made, Sought, empty, merged};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, ChainElement, Expression, FunctionBody, NewExpression, Statement};
use oxc_span::GetSpan;

const MERGING: [&str; 9] = ["concat", "join", "extend", "assign", "cn", "cx", "clsx", "classnames", "twMerge"];
const MERGING_STARTS: [&str; 6] = ["merge", "compose", "combine", "chain", "deepMerge", "deepmerge"];
const CONVERTING: [&str; 6] = ["String", "Number", "Boolean", "BigInt", "parseInt", "parseFloat"];
const COPYING: [&str; 5] = ["Headers", "Set", "Map", "URLSearchParams", "Array"];

fn merges(name: &str) -> bool {
    name == "twJoin" || MERGING.contains(&name) || MERGING_STARTS.iter().any(|start| name.starts_with(start))
}

impl<'b> Sought<'_, 'b> {
    pub fn chained(&self, expression: &'b Expression<'b>) -> Made {
        let Expression::ChainExpression(chain) = expression else { return Made::No };
        match &chain.expression {
            ChainElement::CallExpression(call) => self.call(call),
            ChainElement::TSNonNullExpression(cast) => self.of(&cast.expression),
            _ => Made::No,
        }
    }

    pub fn call(&self, call: &'b CallExpression<'b>) -> Made {
        let callee = call.callee.get_inner_expression();
        let arguments = call.arguments.iter().filter_map(Argument::as_expression);
        if let Expression::Identifier(identifier) = callee
            && CONVERTING.contains(&identifier.name.as_str())
        {
            return self.changed_if(arguments);
        }
        let (name, receiver) = match callee {
            Expression::Identifier(identifier) => (identifier.name.as_str(), None),
            Expression::StaticMemberExpression(member) => (member.property.name.as_str(), Some(&member.object)),
            _ => return Made::No,
        };
        if let Some(receiver) = receiver
            && name != "bind"
            && self.of(receiver) != Made::No
        {
            return Made::Changed;
        }
        if !merges(name) {
            return Made::No;
        }
        let parts = arguments.filter(|argument| !empty(argument)).map(|argument| self.of(argument));
        let mut parts: Vec<Made> = parts.collect();
        if matches!(name, "concat") && receiver.is_some() {
            parts.push(Made::No);
        }
        merged(&parts)
    }

    pub fn constructed(&self, made: &'b NewExpression<'b>) -> Made {
        let Expression::Identifier(identifier) = &made.callee else { return Made::No };
        let mut arguments = made.arguments.iter().filter_map(Argument::as_expression);
        if identifier.name == "Date" {
            return self.changed_if(arguments);
        }
        if !COPYING.contains(&identifier.name.as_str()) {
            return Made::No;
        }
        let held = arguments.next().map_or(Made::No, |argument| self.of(argument));
        if held == Made::Same { Made::Copy } else { held }
    }

    fn calls_it(&self, call: &CallExpression<'b>) -> bool {
        let callee = call.callee.get_inner_expression();
        if self.inputs.path(callee).as_ref() == Some(&self.path) {
            return true;
        }
        let Expression::StaticMemberExpression(member) = callee else { return false };
        matches!(member.property.name.as_str(), "call" | "apply")
            && self.inputs.path(&member.object).as_ref() == Some(&self.path)
    }

    /// The expression does nothing but call the value.
    fn passes_on(&self, expression: &Expression<'b>) -> bool {
        match expression.get_inner_expression() {
            Expression::CallExpression(call) => self.calls_it(call),
            Expression::ChainExpression(chain) => {
                matches!(&chain.expression, ChainElement::CallExpression(call) if self.calls_it(call))
            }
            Expression::AwaitExpression(wait) => self.passes_on(&wait.argument),
            Expression::LogicalExpression(logical) => {
                self.inputs.path(&logical.left).as_ref() == Some(&self.path) && self.passes_on(&logical.right)
            }
            _ => false,
        }
    }

    fn only_passes_on(&self, statement: &Statement<'b>) -> bool {
        match statement {
            Statement::ExpressionStatement(written) => self.passes_on(&written.expression),
            Statement::ReturnStatement(back) => back.argument.as_ref().is_some_and(|value| self.passes_on(value)),
            Statement::BlockStatement(block) => block.body.len() == 1 && self.only_passes_on(&block.body[0]),
            Statement::IfStatement(branch) => {
                let test = self.inputs.path(&branch.test);
                branch.alternate.is_none()
                    && test.as_ref() == Some(&self.path)
                    && self.only_passes_on(&branch.consequent)
            }
            _ => false,
        }
    }

    /// A function that calls the value and does something else too.
    pub fn wrapping(&self, function: &'b Expression<'b>) -> Made {
        let body: Option<&FunctionBody<'b>> = match function {
            Expression::FunctionExpression(function) => function.body.as_deref(),
            Expression::ArrowFunctionExpression(arrow) => {
                if arrow.get_expression().is_some_and(|value| self.passes_on(value)) {
                    return Made::No;
                }
                arrow.body.as_function_body()
            }
            _ => None,
        };
        let Some(body) = body else { return Made::No };
        if body.statements.len() == 1 && self.only_passes_on(&body.statements[0]) {
            return Made::No;
        }
        let calls = self.inputs.nodes.within(body.span()).any(|(_, kind)| match kind {
            AstKind::CallExpression(call) => self.calls_it(call),
            _ => false,
        });
        if calls { Made::Changed } else { Made::No }
    }
}
