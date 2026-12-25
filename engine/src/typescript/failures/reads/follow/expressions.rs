//! What an expression is worth, and what happens while it is worked out.
use super::{Run, Site};
use crate::typescript::failures::calls::view::{View, member_name, view};
use crate::typescript::failures::reads::values::{Kind, Rebuilt, Value};
use crate::typescript::failures::signs::empty::{Empty, empty};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentExpression, AssignmentTarget, BindingPattern, Expression,
    MemberExpression, ObjectExpression, ObjectPropertyKind,
};
use oxc_span::GetSpan;
use oxc_syntax::operator::{AssignmentOperator, LogicalOperator};

impl<'b> Run<'_, 'b> {
    pub(super) fn value(&mut self, expression: &'b Expression<'b>) -> Value {
        let value = self.worked_out(expression);
        if value.rebuilt.is_some() {
            self.worth
                .insert(expression.get_inner_expression().span(), value.clone());
        }
        value
    }

    fn worked_out(&mut self, expression: &'b Expression<'b>) -> Value {
        if let Expression::ChainExpression(_) = expression.get_inner_expression() {
            let value = self.seen(expression);
            return Value { is_cut: false, ..value };
        }
        self.seen(expression)
    }

    fn seen(&mut self, expression: &'b Expression<'b>) -> Value {
        match view(expression) {
            View::Call(call) => match self.site {
                Site::Call(span, empty) if *span == call.span => {
                    self.has_failed = true;
                    Value::empty(empty.clone(), true)
                }
                _ => self.call(call),
            },
            View::Name(name) if name.name == "undefined" => Value::empty(Empty::Undefined, self.is_clause),
            View::Name(name) => {
                let known = self.nodes.symbol(name).and_then(|symbol| self.known.get(&symbol));
                known.cloned().unwrap_or_else(Value::unknown)
            }
            View::Member(member) => self.member(member),
            View::This => Value::unknown(),
            View::Other(other) => self.other(other),
        }
    }

    fn other(&mut self, expression: &'b Expression<'b>) -> Value {
        match expression {
            Expression::BooleanLiteral(literal) => Value::flag(literal.value, self.is_clause && !literal.value),
            Expression::NumericLiteral(number) if number.value == 0.0 => Value::of(Kind::Zero, false),
            Expression::ArrayExpression(list) if !list.elements.is_empty() => self.list(&list.elements),
            Expression::ObjectExpression(object) if !object.properties.is_empty() => self.object(object),
            Expression::NullLiteral(_) | Expression::ArrayExpression(_) | Expression::ObjectExpression(_) => {
                empty(expression).map_or_else(Value::unknown, |empty| Value::empty(empty, self.is_clause))
            }
            Expression::LogicalExpression(logical) => self.logical(logical),
            Expression::ConditionalExpression(choice) => self.choice(choice),
            Expression::UnaryExpression(unary) => self.not(unary.operator, &unary.argument),
            Expression::BinaryExpression(binary) => self.compared(binary),
            Expression::AssignmentExpression(set) => self.assign(set),
            Expression::SequenceExpression(sequence) => sequence
                .expressions
                .iter()
                .fold(Value::unknown(), |_, each| self.value(each)),
            Expression::TemplateLiteral(template) => {
                template.expressions.iter().for_each(|each| drop(self.value(each)));
                Value::unknown()
            }
            Expression::NewExpression(made) => self.made_object(made),
            Expression::YieldExpression(given) => {
                given.argument.as_ref().map(|given| self.value(given));
                Value::unknown()
            }
            _ => Value::unknown(),
        }
    }

    fn member(&mut self, member: &'b MemberExpression<'b>) -> Value {
        let base = self.value_inside(member.object());
        if base.is_cut {
            return base;
        }
        if base.own && base.is_missing() {
            if member.optional() {
                return Value {
                    is_cut: true,
                    ..Value::empty(Empty::Undefined, true)
                };
            }
            self.has_thrown = true;
            return Value::unknown();
        }
        if let MemberExpression::ComputedMemberExpression(place) = member {
            let is_place = base.is_list() && matches!(place.expression, Expression::NumericLiteral(_));
            if is_place {
                return Value::empty(Empty::Undefined, base.own);
            }
            self.value(&place.expression);
        }
        member_name(member).map_or_else(Value::unknown, |name| base.member(name))
    }

    /// The value of an object inside a chain, which keeps whether the chain ended.
    pub(super) fn value_inside(&mut self, object: &'b Expression<'b>) -> Value {
        match object.get_inner_expression() {
            Expression::ChainExpression(_) => self.value(object),
            _ => self.seen(object),
        }
    }

    fn list(&mut self, elements: &'b [ArrayExpressionElement<'b>]) -> Value {
        let mut values = Vec::new();
        let mut spread = Vec::new();
        for element in elements {
            match element {
                ArrayExpressionElement::SpreadElement(inner) => spread.push(self.value(&inner.argument)),
                ArrayExpressionElement::Elision(_) => values.push(Value::unknown()),
                element => values.extend(element.as_expression().map(|element| self.value(element))),
            }
        }
        let is_empty = |value: &Value| value.own && value.is_list();
        match (spread.iter().any(is_empty), spread.is_empty()) {
            (true, _) if values.is_empty() && spread.iter().all(is_empty) => Value::empty(Empty::List, true),
            (true, _) => Value::rebuilt(Rebuilt::List),
            (false, true) => Value::of(Kind::Several(values), false),
            (false, false) => Value::unknown(),
        }
    }

    fn object(&mut self, object: &'b ObjectExpression<'b>) -> Value {
        let mut is_rebuilt = false;
        for property in &object.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let value = self.value(&spread.argument);
                    is_rebuilt |= value.rebuilt == Some(Rebuilt::Object)
                        || value.own && matches!(value.kind, Kind::Empty(Empty::Object(_)))
                        || Self::is_missing_own(&value);
                }
                ObjectPropertyKind::ObjectProperty(property) => {
                    self.value(&property.value);
                }
            }
        }
        if is_rebuilt {
            Value::rebuilt(Rebuilt::Object)
        } else {
            Value::unknown()
        }
    }

    pub(super) fn bind(&mut self, pattern: &'b BindingPattern<'b>, value: Value) {
        match pattern {
            BindingPattern::BindingIdentifier(name) => {
                if let Some(symbol) = name.symbol_id.get() {
                    self.counted.extend(value.tells.then_some(symbol));
                    self.known.insert(symbol, value);
                }
            }
            BindingPattern::AssignmentPattern(given) => {
                let is_left_out = value.kind == Kind::Empty(Empty::Undefined) && value.own;
                let value = if is_left_out {
                    Value {
                        own: true,
                        ..self.value(&given.right)
                    }
                } else {
                    value
                };
                self.bind(&given.left, value);
            }
            BindingPattern::ObjectPattern(object) => {
                self.has_thrown |= Self::is_missing_own(&value);
                for property in &object.properties {
                    let name = property.key.static_name();
                    let name = name.as_ref().and_then(|name| name.as_str());
                    self.bind(
                        &property.value,
                        name.map_or_else(Value::unknown, |name| value.member(name)),
                    );
                }
            }
            BindingPattern::ArrayPattern(list) => {
                self.has_thrown |= Self::is_missing_own(&value);
                for (at, element) in list.elements.iter().enumerate() {
                    let given = match &value.kind {
                        Kind::Several(values) => values.get(at).cloned().unwrap_or_else(Value::unknown),
                        Kind::Empty(Empty::List) => Value::empty(Empty::Undefined, value.own),
                        _ => Value::unknown(),
                    };
                    if let Some(element) = element {
                        self.bind(element, given);
                    }
                }
            }
        }
    }

    fn assign(&mut self, set: &'b AssignmentExpression<'b>) -> Value {
        let AssignmentTarget::AssignmentTargetIdentifier(name) = &set.left else {
            let value = self.value(&set.right);
            self.set_member(&set.left);
            return value;
        };
        let Some(symbol) = self.nodes.symbol(name) else {
            return self.value(&set.right);
        };
        let before = self.known.get(&symbol).cloned().unwrap_or_else(Value::unknown);
        let is_open = match set.operator {
            AssignmentOperator::Assign => true,
            AssignmentOperator::LogicalOr | AssignmentOperator::LogicalNullish => {
                let needs = set.operator.to_logical_operator() == Some(LogicalOperator::Or);
                let is_open = if needs {
                    before.truth() == Some(false)
                } else {
                    before.is_missing()
                };
                if !is_open || !before.own {
                    self.maybe(set.span.start, 0, |run| run.value(&set.right));
                    return before;
                }
                true
            }
            _ => false,
        };
        let was_plain = set.operator.is_assign();
        let value = if was_plain {
            self.value(&set.right)
        } else {
            self.because(|run| run.value(&set.right))
        };
        if before.own {
            self.takes_place(&value);
        }
        let value = if is_open { value } else { Value::unknown() };
        let is_told = value.tells || (self.because && was_plain && value.kind != Kind::Unknown && !value.own);
        self.counted.extend((is_told && self.has_failed).then_some(symbol));
        self.known.insert(symbol, value.clone());
        value
    }

    /// `settings.theme = theme` changes the empty value itself.
    fn set_member(&mut self, target: &'b AssignmentTarget<'b>) {
        let Some(member) = target
            .as_simple_assignment_target()
            .and_then(|target| target.as_member_expression())
        else {
            return;
        };
        let value = self.value(member.object());
        if Self::is_missing_own(&value) {
            self.has_thrown = true;
        }
        if let Kind::Empty(kind @ (Empty::List | Empty::Object(_))) = &value.kind
            && value.own
        {
            let rebuilt = if *kind == Empty::List {
                Rebuilt::List
            } else {
                Rebuilt::Object
            };
            self.rebuild(member.object(), rebuilt);
        }
    }

    pub(super) fn rebuild(&mut self, object: &'b Expression<'b>, rebuilt: Rebuilt) {
        if let View::Name(name) = view(object)
            && let Some(symbol) = self.nodes.symbol(name)
        {
            self.known.insert(symbol, Value::rebuilt(rebuilt));
        }
    }

    pub(super) fn arguments(&mut self, arguments: &'b [Argument<'b>]) -> Vec<Value> {
        let mut values = Vec::new();
        for argument in arguments {
            values.push(match argument {
                Argument::SpreadElement(spread) => {
                    self.value(&spread.argument);
                    Value::unknown()
                }
                argument => argument
                    .as_expression()
                    .map_or_else(Value::unknown, |given| self.argument(given)),
            });
        }
        values
    }
}
