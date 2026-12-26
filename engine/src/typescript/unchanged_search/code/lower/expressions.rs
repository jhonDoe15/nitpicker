use super::super::types::key_name;
use super::super::{From, How, Id, Item, Joint, Key, Kind, Literal, Operator};
use super::Builder;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentExpression, AssignmentOperator, BinaryOperator, ChainElement,
    Expression, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXChild, JSXElement, LogicalOperator,
    MemberExpression, ObjectExpression, ObjectPropertyKind, PropertyKind, RegExpFlags, UnaryOperator,
};
use oxc_span::{GetSpan, Span};

fn joint(operator: LogicalOperator) -> Joint {
    match operator {
        LogicalOperator::And => Joint::And,
        LogicalOperator::Or => Joint::Or,
        LogicalOperator::Coalesce => Joint::Missing,
    }
}

fn operator(operator: BinaryOperator) -> Operator {
    match operator {
        BinaryOperator::Equality | BinaryOperator::StrictEquality => Operator::Same,
        BinaryOperator::Inequality | BinaryOperator::StrictInequality => Operator::Different,
        BinaryOperator::In | BinaryOperator::Instanceof => Operator::In,
        BinaryOperator::LessThan | BinaryOperator::LessEqualThan => Operator::Less,
        BinaryOperator::GreaterThan | BinaryOperator::GreaterEqualThan => Operator::More,
        _ => Operator::Math,
    }
}

impl Builder<'_> {
    pub fn expression(&mut self, expression: &Expression) -> Id {
        let span = expression.span();
        if let Some(member) = expression.as_member_expression() {
            return self.member(member);
        }
        let kind = match expression {
            Expression::StringLiteral(text) => {
                Kind::Literal(Literal::Text(text.value.as_str().unwrap_or_default().to_string()))
            }
            Expression::NumericLiteral(number) => Kind::Literal(Literal::Number(number.value)),
            Expression::BooleanLiteral(flag) => Kind::Literal(Literal::Flag(flag.value)),
            Expression::RegExpLiteral(pattern) => {
                let flags = pattern.regex.flags;
                let remembers = flags.contains(RegExpFlags::G) || flags.contains(RegExpFlags::Y);
                Kind::Literal(Literal::Pattern { remembers })
            }
            Expression::NullLiteral(_) => Kind::Literal(Literal::Null),
            Expression::Identifier(name) if name.name == "undefined" => Kind::Literal(Literal::Null),
            Expression::Identifier(name) => return self.name(name),
            Expression::ThisExpression(_) => Kind::This,
            Expression::TemplateLiteral(template) => {
                Kind::Template(template.expressions.iter().map(|part| self.expression(part)).collect())
            }
            Expression::ArrayExpression(array) => Kind::Array(
                array
                    .elements
                    .iter()
                    .filter_map(|element| {
                        let (value, spread) = match element {
                            ArrayExpressionElement::SpreadElement(spread) => (&spread.argument, true),
                            other => (other.as_expression()?, false),
                        };
                        Some(Item {
                            value: self.expression(value),
                            spread,
                        })
                    })
                    .collect(),
            ),
            Expression::ObjectExpression(object) => self.object(object),
            Expression::ArrowFunctionExpression(arrow) => return self.arrow(arrow, None),
            Expression::FunctionExpression(function) => return self.function(function, None),
            Expression::ClassExpression(class) => return self.class(class),
            Expression::AssignmentExpression(assignment) => return self.assignment(assignment),
            Expression::UpdateExpression(update) => {
                let target = self.simple_target(&update.argument);
                let id = self.add(Kind::Step(target), span);
                if let Kind::Name(symbol) = self.module.nodes[target].kind {
                    self.module.symbols[symbol].assigned.push(id);
                }
                return id;
            }
            Expression::AwaitExpression(wait) => Kind::Await(self.expression(&wait.argument)),
            Expression::YieldExpression(given) => {
                Kind::Yield(given.argument.as_ref().map(|argument| self.expression(argument)))
            }
            Expression::BinaryExpression(binary) => {
                let (left, right) = (self.expression(&binary.left), self.expression(&binary.right));
                Kind::Binary {
                    operator: operator(binary.operator),
                    left,
                    right,
                }
            }
            Expression::LogicalExpression(logical) => {
                let (left, right) = (self.expression(&logical.left), self.expression(&logical.right));
                Kind::Logic {
                    joint: joint(logical.operator),
                    left,
                    right,
                }
            }
            Expression::ConditionalExpression(choice) => Kind::Choice {
                test: self.expression(&choice.test),
                yes: self.expression(&choice.consequent),
                no: self.expression(&choice.alternate),
            },
            Expression::UnaryExpression(unary) => {
                let argument = self.expression(&unary.argument);
                match unary.operator {
                    UnaryOperator::LogicalNot => Kind::Not(argument),
                    UnaryOperator::Delete => Kind::Delete(argument),
                    _ => Kind::Unary(argument),
                }
            }
            Expression::CallExpression(call) => {
                let callee = self.expression(&call.callee);
                Kind::Call {
                    callee,
                    given: self.given(&call.arguments),
                    makes: false,
                }
            }
            Expression::NewExpression(call) => {
                let callee = self.expression(&call.callee);
                Kind::Call {
                    callee,
                    given: self.given(&call.arguments),
                    makes: true,
                }
            }
            Expression::ChainExpression(chain) => return self.chain(&chain.expression),
            Expression::SequenceExpression(sequence) => {
                Kind::Sequence(sequence.expressions.iter().map(|part| self.expression(part)).collect())
            }
            Expression::JSXElement(element) => return self.element(element),
            Expression::JSXFragment(fragment) => {
                let children = self.shown(&fragment.children);
                Kind::Element {
                    attributes: Vec::new(),
                    children,
                }
            }
            Expression::ParenthesizedExpression(inner) => return self.expression(&inner.expression),
            Expression::TSAsExpression(inner) => return self.expression(&inner.expression),
            Expression::TSSatisfiesExpression(inner) => return self.expression(&inner.expression),
            Expression::TSNonNullExpression(inner) => return self.expression(&inner.expression),
            Expression::TSTypeAssertion(inner) => return self.expression(&inner.expression),
            Expression::TSInstantiationExpression(inner) => return self.expression(&inner.expression),
            Expression::TaggedTemplateExpression(tagged) => {
                let tag = self.expression(&tagged.tag);
                let parts = tagged.quasi.expressions.iter().map(|part| self.expression(part));
                Kind::Unread([tag].into_iter().chain(parts.collect::<Vec<_>>()).collect())
            }
            Expression::ImportExpression(import) => Kind::Unread(vec![self.expression(&import.source)]),
            Expression::Super(_) | Expression::V8IntrinsicExpression(_) => Kind::Unread(Vec::new()),
            _ => Kind::Literal(Literal::Other),
        };
        self.add(kind, span)
    }

    fn chain(&mut self, element: &ChainElement) -> Id {
        match element {
            ChainElement::CallExpression(call) => {
                let callee = self.expression(&call.callee);
                let given = self.given(&call.arguments);
                self.add(
                    Kind::Call {
                        callee,
                        given,
                        makes: false,
                    },
                    call.span,
                )
            }
            ChainElement::TSNonNullExpression(inner) => self.expression(&inner.expression),
            other => match other.as_member_expression() {
                Some(member) => self.member(member),
                None => self.other(element.span()),
            },
        }
    }

    fn given(&mut self, arguments: &[Argument]) -> Vec<Item> {
        let items = arguments.iter().filter_map(|argument| {
            let (value, spread) = match argument {
                Argument::SpreadElement(spread) => (&spread.argument, true),
                other => (other.as_expression()?, false),
            };
            Some(Item {
                value: self.expression(value),
                spread,
            })
        });
        items.collect()
    }

    pub fn member(&mut self, member: &MemberExpression) -> Id {
        let object = self.expression(member.object());
        let kind = match member {
            MemberExpression::StaticMemberExpression(member) => Kind::Member {
                object,
                name: member.property.name.to_string(),
            },
            MemberExpression::PrivateFieldExpression(member) => Kind::Member {
                object,
                name: format!("#{}", member.field.name),
            },
            MemberExpression::ComputedMemberExpression(member) => match &member.expression {
                Expression::StringLiteral(name) => Kind::Member {
                    object,
                    name: name.value.as_str().unwrap_or_default().to_string(),
                },
                key => Kind::Index {
                    object,
                    key: self.expression(key),
                },
            },
        };
        self.add(kind, member.span())
    }

    fn object(&mut self, object: &ObjectExpression) -> Kind {
        let entries = object.properties.iter().map(|property| match property {
            ObjectPropertyKind::SpreadProperty(spread) => (Key::Spread, self.expression(&spread.argument)),
            ObjectPropertyKind::ObjectProperty(property) => {
                let known = key_name(&property.key).filter(|_| !property.computed).map(Key::Name);
                let key = known.unwrap_or_else(|| match property.key.as_expression() {
                    Some(key) => Key::Computed(self.expression(key)),
                    None => Key::Computed(self.other(property.key.span())),
                });
                let value = match property.kind {
                    PropertyKind::Init => self.expression(&property.value),
                    _ => self.add(Kind::Unread(Vec::new()), property.value.span()),
                };
                (key, value)
            }
        });
        Kind::Object(entries.collect())
    }

    fn assignment(&mut self, assignment: &AssignmentExpression) -> Id {
        let how = match assignment.operator {
            AssignmentOperator::Assign => How::Set,
            AssignmentOperator::LogicalAnd => How::Keep(Joint::And),
            AssignmentOperator::LogicalOr => How::Keep(Joint::Or),
            AssignmentOperator::LogicalNullish => How::Keep(Joint::Missing),
            _ => How::Compute,
        };
        let value = self.expression(&assignment.right);
        let mut written = Vec::new();
        let from = (how != How::Compute).then_some(From::Value(value));
        let target = self.target(&assignment.left, from, &mut written);
        let id = self.add(Kind::Assign { target, value, how }, assignment.span);
        for symbol in written {
            self.module.symbols[symbol].assigned.push(id);
        }
        id
    }

    fn shown(&mut self, children: &[JSXChild]) -> Vec<Id> {
        let shown = children.iter().filter_map(|child| match child {
            JSXChild::Element(element) => Some(self.element(element)),
            JSXChild::Fragment(fragment) => {
                let children = self.shown(&fragment.children);
                let kind = Kind::Element {
                    attributes: Vec::new(),
                    children,
                };
                Some(self.add(kind, fragment.span))
            }
            JSXChild::ExpressionContainer(container) => {
                container.expression.as_expression().map(|inner| self.expression(inner))
            }
            JSXChild::Spread(spread) => Some(self.expression(&spread.expression)),
            JSXChild::Text(_) => None,
        });
        shown.collect()
    }

    fn attribute(&mut self, value: Option<&JSXAttributeValue>, span: Span) -> Id {
        match value {
            Some(JSXAttributeValue::ExpressionContainer(container)) => match container.expression.as_expression() {
                Some(inner) => self.expression(inner),
                None => self.other(span),
            },
            Some(JSXAttributeValue::Element(element)) => self.element(element),
            _ => self.other(span),
        }
    }

    fn element(&mut self, element: &JSXElement) -> Id {
        let opening = &element.opening_element;
        let attributes = opening.attributes.iter().map(|item| match item {
            JSXAttributeItem::SpreadAttribute(spread) => ("...".to_string(), self.expression(&spread.argument)),
            JSXAttributeItem::Attribute(attribute) => {
                let name = match &attribute.name {
                    JSXAttributeName::Identifier(name) => name.name.to_string(),
                    JSXAttributeName::NamespacedName(name) => name.name.name.to_string(),
                };
                (name, self.attribute(attribute.value.as_ref(), attribute.span))
            }
        });
        let attributes = attributes.collect();
        let children = self.shown(&element.children);
        self.add(Kind::Element { attributes, children }, element.span)
    }
}
