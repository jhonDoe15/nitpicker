//! The names that stand for a prop, and the expressions that are built from one.
use super::{callee_name, declarators};
use crate::typescript::row_fetches::find::Callable;
use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingPattern, CallExpression, ChainElement, Expression, ObjectPattern,
    ObjectPropertyKind, PropertyKey, Statement,
};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator};

const MAX_DEPTH: usize = 8;
/// Methods that answer a question about a value and hold nothing of it.
const ASKS: [&str; 10] = [
    "includes",
    "some",
    "every",
    "has",
    "startsWith",
    "endsWith",
    "test",
    "isArray",
    "indexOf",
    "findIndex",
];
/// First words of a function that asks a question.
const QUESTIONS: [&str; 4] = ["is", "has", "can", "should"];

pub struct Sources<'n, 'b> {
    nodes: &'n Nodes<'b>,
    named: Vec<(SymbolId, String)>,
    whole: Option<SymbolId>,
}

/// What an expression takes from a prop.
pub struct Derived {
    pub prop: String,
    /// It takes a member of the prop, or spreads it, so the prop is a record.
    pub record: bool,
}

fn record(found: Option<Derived>) -> Option<Derived> {
    found.map(|found| Derived { record: true, ..found })
}

impl<'b> Sources<'_, 'b> {
    fn take(&mut self, pattern: &ObjectPattern) {
        for property in &pattern.properties {
            let PropertyKey::StaticIdentifier(key) = &property.key else {
                continue;
            };
            let target = match &property.value {
                BindingPattern::AssignmentPattern(assignment) => &assignment.left,
                other => other,
            };
            if let Some(symbol) = target.get_binding_identifier().and_then(|name| name.symbol_id.get()) {
                self.named.push((symbol, key.name.to_string()));
            }
        }
    }

    pub fn of_names<'n>(nodes: &'n Nodes<'b>, named: Vec<(SymbolId, String)>) -> Sources<'n, 'b> {
        Sources {
            nodes,
            named,
            whole: None,
        }
    }

    /// The props of a component.
    pub fn of<'n>(
        nodes: &'n Nodes<'b>,
        callable: Callable<'b, 'b>,
        statements: &'b [Statement<'b>],
    ) -> Option<Sources<'n, 'b>> {
        let mut sources = Sources::of_names(nodes, Vec::new());
        match &callable.params.items.first()?.pattern {
            BindingPattern::ObjectPattern(pattern) => sources.take(pattern),
            BindingPattern::BindingIdentifier(name) => sources.whole = name.symbol_id.get(),
            _ => return None,
        }
        for declarator in declarators(statements) {
            let (BindingPattern::ObjectPattern(pattern), Some(init)) = (&declarator.id, &declarator.init) else {
                continue;
            };
            let whole = matches!(init.get_inner_expression(), Expression::Identifier(name)
                if sources.whole.is_some() && nodes.symbol(name) == sources.whole);
            if whole {
                sources.take(pattern);
            }
        }
        Some(sources)
    }

    /// The parameters of a hook, by their names.
    pub fn parameters<'n>(nodes: &'n Nodes<'b>, callable: Callable<'b, 'b>) -> Sources<'n, 'b> {
        let named = callable.params.items.iter().filter_map(|item| {
            let name = item.pattern.get_binding_identifier()?;
            Some((name.symbol_id.get()?, name.name.to_string()))
        });
        Sources::of_names(nodes, named.collect())
    }

    /// The code reads the prop.
    pub fn reads(&self, region: Span, prop: &str) -> bool {
        self.nodes.names(region).any(|symbol| {
            self.whole == Some(symbol) || self.named.iter().any(|(known, name)| *known == symbol && name == prop)
        })
    }

    pub fn of_expression(&self, expression: &Expression<'b>) -> Option<Derived> {
        self.derived(expression, 0)
    }

    fn named(&self, symbol: SymbolId) -> Option<Derived> {
        let found = self.named.iter().find(|(known, _)| *known == symbol)?;
        Some(Derived {
            prop: found.1.clone(),
            record: false,
        })
    }

    /// A variable of the component, worked out from a prop.
    fn variable(&self, symbol: SymbolId, depth: usize) -> Option<Derived> {
        let declarator = self.nodes.declarator(symbol)?;
        if self.nodes.semantic.scoping().symbol_is_mutated(symbol) {
            return None;
        }
        let init = declarator.init.as_ref()?;
        let found = self.derived(init, depth + 1)?;
        match declarator.id {
            BindingPattern::BindingIdentifier(_) => Some(found),
            _ => record(Some(found)),
        }
    }

    fn derived(&self, expression: &Expression<'b>, depth: usize) -> Option<Derived> {
        if depth > MAX_DEPTH {
            return None;
        }
        let deeper = |inner: &Expression<'b>| self.derived(inner, depth + 1);
        match expression.get_inner_expression() {
            Expression::Identifier(name) => {
                let symbol = self.nodes.symbol(name)?;
                self.named(symbol).or_else(|| self.variable(symbol, depth))
            }
            Expression::StaticMemberExpression(member) => {
                let name = member.property.name.as_str();
                self.member(&member.object, name, depth)
            }
            Expression::ComputedMemberExpression(member) => record(deeper(&member.object)),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => {
                    self.member(&member.object, member.property.name.as_str(), depth)
                }
                ChainElement::CallExpression(call) => self.call(call, depth),
                ChainElement::ComputedMemberExpression(member) => record(deeper(&member.object)),
                _ => None,
            },
            Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::And => {
                deeper(&logical.left).or_else(|| deeper(&logical.right))
            }
            Expression::LogicalExpression(logical) => deeper(&logical.right),
            Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
                deeper(&binary.left).or_else(|| deeper(&binary.right))
            }
            Expression::TemplateLiteral(template) => template.expressions.iter().find_map(deeper),
            Expression::CallExpression(call) => self.call(call, depth),
            Expression::NewExpression(made) => made
                .arguments
                .iter()
                .filter_map(Argument::as_expression)
                .find_map(deeper),
            Expression::AwaitExpression(waited) => deeper(&waited.argument),
            Expression::ArrayExpression(array) => array.elements.iter().find_map(|element| match element {
                ArrayExpressionElement::SpreadElement(spread) => record(deeper(&spread.argument)),
                other => deeper(other.as_expression()?),
            }),
            Expression::ConditionalExpression(choice) => {
                deeper(&choice.consequent).or_else(|| deeper(&choice.alternate))
            }
            Expression::ObjectExpression(object) => {
                let keyed = object.properties.iter().any(
                    |property| matches!(property, ObjectPropertyKind::ObjectProperty(property) if property.computed),
                );
                if keyed {
                    return None;
                }
                object.properties.iter().find_map(|property| match property {
                    ObjectPropertyKind::SpreadProperty(spread) => record(deeper(&spread.argument)),
                    ObjectPropertyKind::ObjectProperty(property) => deeper(&property.value),
                })
            }
            _ => None,
        }
    }

    fn call(&self, call: &'b CallExpression<'b>, depth: usize) -> Option<Derived> {
        let name = callee_name(call)?;
        if name == "useMemo" {
            let first = call.arguments.first()?.as_expression()?;
            return self.returned(first, depth + 1);
        }
        let question = words(name)
            .first()
            .is_some_and(|word| QUESTIONS.contains(&word.as_str()));
        if name.starts_with("use") || question || ASKS.contains(&name) || name == "Boolean" {
            return None;
        }
        let of = match call.callee.get_inner_expression() {
            Expression::StaticMemberExpression(member) => self.derived(&member.object, depth + 1),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => self.derived(&member.object, depth + 1),
                _ => None,
            },
            _ => None,
        };
        of.or_else(|| {
            call.arguments
                .iter()
                .filter_map(Argument::as_expression)
                .find_map(|argument| {
                    let function = matches!(argument, Expression::ArrowFunctionExpression(_));
                    (!function).then(|| self.derived(argument, depth + 1)).flatten()
                })
        })
    }

    fn member(&self, object: &Expression<'b>, name: &str, depth: usize) -> Option<Derived> {
        let whole = matches!(object.get_inner_expression(), Expression::Identifier(owner)
            if self.whole.is_some() && self.nodes.symbol(owner) == self.whole);
        if whole {
            return Some(Derived {
                prop: name.to_string(),
                record: false,
            });
        }
        if name == "length" {
            return None;
        }
        record(self.derived(object, depth + 1))
    }

    /// What a function gives back: the body of an arrow, or what its `return`s say.
    pub fn returned(&self, function: &Expression<'b>, depth: usize) -> Option<Derived> {
        let body = match function.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => {
                if let Some(expression) = arrow.get_expression() {
                    return self.derived(expression, depth + 1);
                }
                arrow.get_function_body()?.span
            }
            Expression::FunctionExpression(found) => found.body.as_ref()?.span,
            _ => return None,
        };
        self.nodes.within(body).find_map(|(_, kind)| match kind {
            AstKind::ReturnStatement(found) => self.derived(found.argument.as_ref()?, depth + 1),
            _ => None,
        })
    }

    /// The state members of which the code reads.
    pub fn is_read_as_record(&self, value: SymbolId) -> bool {
        self.nodes.uses(value).any(|id| {
            let span = self.nodes.semantic.nodes().kind(id).span();
            match self.nodes.above(id).1 {
                AstKind::StaticMemberExpression(member) => member.object.span().contains_inclusive(span),
                AstKind::SpreadElement(_) => true,
                _ => false,
            }
        })
    }
}
