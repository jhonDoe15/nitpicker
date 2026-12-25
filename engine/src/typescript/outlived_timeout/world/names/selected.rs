//! Reading a name of an object, a class or a package, and plain values.
use super::Value;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use oxc_ast::ast::{ClassElement, ObjectPropertyKind};
use oxc_syntax::operator::BinaryOperator;

impl<'w> World<'w> {
    /// The class around the code that says `this`.
    fn this_class(&self, this: At<'w>) -> Option<At<'w>> {
        this.ancestors().find(|above| matches!(above.kind(), AstKind::Class(_)))
    }

    /// What `object.name` stands for.
    pub fn selected(&self, object: At<'w>, name: &str) -> Option<Value<'w>> {
        if matches!(object.kind(), AstKind::ThisExpression(_)) {
            return self.of_member(self.this_class(object)?, name);
        }
        self.step_into(self.value(object), name)
    }

    pub fn step_into(&self, value: Value<'w>, name: &str) -> Option<Value<'w>> {
        match value {
            Value::Package { package, path } if path.is_empty() => Some(Value::Package {
                package,
                path: name.to_string(),
            }),
            Value::Package { package, path } => Some(Value::Package {
                package,
                path: format!("{path}.{name}"),
            }),
            Value::Global(path) => Some(Value::Global(format!("{path}.{name}"))),
            Value::Parameter { parameter, mut path } => {
                path.push(name.to_string());
                Some(Value::Parameter { parameter, path })
            }
            Value::Code(code) => match code.kind() {
                AstKind::Program(_) => self.exported(code.file, name),
                AstKind::ObjectExpression(_) => self.property(code, name).map(|found| self.value(found)),
                AstKind::NewExpression(_) => match self.value(code.callee()?) {
                    Value::Code(class) => self.of_member(class, name),
                    _ => None,
                },
                AstKind::ArrayExpression(it) => {
                    let element = it.elements.get(name.parse::<usize>().ok()?)?.as_expression()?;
                    Some(self.value(code.to(element)))
                }
                AstKind::Class(_) => self.of_member(code, name),
                _ => None,
            },
            Value::Unknown => None,
        }
    }

    /// The value of a property of an object literal, also of one that it spreads.
    pub fn property(&self, object: At<'w>, name: &str) -> Option<At<'w>> {
        let key = (object.key(), name.to_string());
        if let Some(known) = self.properties.borrow().get(&key) {
            return *known;
        }
        self.properties.borrow_mut().insert(key.clone(), None);
        let found = self.found_property(object, name);
        self.properties.borrow_mut().insert(key, found);
        found
    }

    fn found_property(&self, object: At<'w>, name: &str) -> Option<At<'w>> {
        let AstKind::ObjectExpression(it) = object.bare().kind() else {
            return None;
        };
        it.properties
            .iter()
            .rev()
            .filter(|_| self.step(1))
            .find_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(it) => it
                    .key
                    .is_specific_static_name(name)
                    .then(|| object.to(&it.value).bare()),
                ObjectPropertyKind::SpreadProperty(it) => match self.value(object.to(&it.argument)) {
                    Value::Code(spread) if spread != object => self.property(spread, name),
                    _ => None,
                },
            })
    }

    /// Whether every property of an object literal is written out where the engine sees it.
    pub fn is_shown(&self, object: At<'w>) -> bool {
        let AstKind::ObjectExpression(it) = object.kind() else {
            return false;
        };
        if let Some(known) = self.shown.borrow().get(&object.key()) {
            return *known;
        }
        self.shown.borrow_mut().insert(object.key(), false);
        let found = it.properties.iter().all(|property| match property {
            ObjectPropertyKind::ObjectProperty(it) => !it.computed,
            ObjectPropertyKind::SpreadProperty(it) => {
                matches!(self.value(object.to(&it.argument)), Value::Code(spread) if self.is_shown(spread))
            }
        });
        self.shown.borrow_mut().insert(object.key(), found);
        found
    }

    /// The object literal that an expression stands for.
    pub fn object(&self, at: At<'w>) -> Option<At<'w>> {
        match self.value(at) {
            Value::Code(code) if matches!(code.kind(), AstKind::ObjectExpression(_)) => Some(code),
            _ => None,
        }
    }

    pub fn superclass(&self, class: At<'w>) -> Option<Value<'w>> {
        let AstKind::Class(it) = class.kind() else { return None };
        it.heritage_expression().map(|above| self.value(class.to(above)))
    }

    /// A method, a field, or a field that the constructor takes or sets.
    pub fn of_member(&self, class: At<'w>, name: &str) -> Option<Value<'w>> {
        let AstKind::Class(it) = class.kind() else { return None };
        if !self.step(1) {
            return None;
        }
        let found = it.body.body.iter().find_map(|element| match element {
            ClassElement::MethodDefinition(it) if it.key.static_name().is_some_and(|key| key == name) => {
                Some(Value::Code(class.to(&*it.value)))
            }
            ClassElement::PropertyDefinition(it) if it.key.static_name().is_some_and(|key| key == name) => {
                match &it.value {
                    Some(value) => Some(self.value(class.to(value))),
                    None => self
                        .set_in_constructor(class, name)
                        .or(Some(Value::Code(class.to(&**it)))),
                }
            }
            ClassElement::MethodDefinition(it) if it.kind.is_constructor() => {
                let given = class
                    .to(&*it.value)
                    .parameters()
                    .into_iter()
                    .find(|parameter| match parameter.kind() {
                        AstKind::FormalParameter(it) => {
                            (it.accessibility.is_some() || it.readonly)
                                && it
                                    .pattern
                                    .get_binding_identifier()
                                    .is_some_and(|given| given.name == name)
                        }
                        _ => false,
                    })?;
                Some(Value::Parameter {
                    parameter: given,
                    path: Vec::new(),
                })
            }
            _ => None,
        });
        found
            .or_else(|| self.set_in_constructor(class, name))
            .or_else(|| match self.superclass(class)? {
                Value::Code(above) if above != class => self.of_member(above, name),
                _ => None,
            })
    }

    fn set_in_constructor(&self, class: At<'w>, name: &str) -> Option<Value<'w>> {
        let AstKind::Class(it) = class.kind() else { return None };
        let constructor = it.body.body.iter().find_map(|element| match element {
            ClassElement::MethodDefinition(it) if it.kind.is_constructor() => Some(class.to(&*it.value)),
            _ => None,
        })?;
        constructor.own().find_map(|inner| {
            let AstKind::AssignmentExpression(it) = inner.kind() else {
                return None;
            };
            let (object, set) = inner.to(&it.left).member()?;
            (matches!(object.kind(), AstKind::ThisExpression(_)) && set == name)
                .then(|| self.value(inner.to(&it.right)))
        })
    }

    pub fn string(&self, at: At<'w>) -> Option<String> {
        let Value::Code(code) = self.value(at) else { return None };
        match code.kind() {
            AstKind::StringLiteral(it) => Some(it.value.as_str().unwrap_or_default().to_string()),
            AstKind::TemplateLiteral(it) if it.expressions.is_empty() => {
                Some(it.quasis.iter().map(|part| part.value.raw.as_str()).collect())
            }
            _ => None,
        }
    }

    pub fn number(&self, at: At<'w>) -> Option<f64> {
        match self.value(at) {
            Value::Code(code) => self.counted(code),
            _ => None,
        }
    }

    fn counted(&self, code: At<'w>) -> Option<f64> {
        match code.kind() {
            AstKind::NumericLiteral(it) => Some(it.value),
            AstKind::BinaryExpression(it) => {
                let (left, right) = (self.number(code.to(&it.left))?, self.number(code.to(&it.right))?);
                match it.operator {
                    BinaryOperator::Multiplication => Some(left * right),
                    BinaryOperator::Addition => Some(left + right),
                    BinaryOperator::Subtraction => Some(left - right),
                    BinaryOperator::Division => Some(left / right),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
