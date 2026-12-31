//! What the limits compare of each class: its methods, its fields and the class it extends.
use crate::typescript::structure::shape::Shape;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, BindingPattern, ChainElement, Class, ClassElement, Expression, FormalParameter, FormalParameters,
    MethodDefinition, MethodDefinitionKind, MethodDefinitionType, PropertyKey, Statement, TSType, TSTypeAnnotation,
};
use oxc_span::{GetSpan, Span};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

static NAME_PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z_$][0-9A-Za-z_$]*(?:\.[A-Za-z_$][0-9A-Za-z_$]*)*$").expect("a path of names")
});

pub struct Measure {
    /// Its own name, else that of the variable it is assigned to.
    pub name: Option<String>,
    pub line: usize,
    pub methods: usize,
    pub fields: usize,
    pub extends: bool,
    /// The names that lead to the class it extends, joined by dots.
    pub base: Option<String>,
}

struct Reader<'r, 'a> {
    shape: &'r Shape<'r, 'a>,
    class: &'a Class<'a>,
}

/// A call of a method of a field of `this`.
struct FieldCall<'a> {
    field: &'a str,
    method: &'a str,
    arguments: &'a [Argument<'a>],
}

/// The object and the name of `object.name` and `object.#name`.
fn member<'e, 'a>(expression: &'e Expression<'a>) -> Option<(&'e Expression<'a>, &'a str, Span)> {
    match expression {
        Expression::StaticMemberExpression(member) => {
            Some((&member.object, member.property.name.as_str(), member.property.span))
        }
        Expression::PrivateFieldExpression(member) => {
            Some((&member.object, member.field.name.as_str(), member.field.span))
        }
        _ => None,
    }
}

impl<'a> Reader<'_, 'a> {
    fn text(&self, span: Span) -> &'a str {
        self.shape.text(span)
    }

    /// The name of a member as it is written, with the brackets of a computed one.
    fn key(&self, key: &PropertyKey<'a>, computed: bool) -> String {
        if computed {
            self.shape.key_text(key, true)
        } else {
            self.text(key.span()).to_string()
        }
    }

    fn method_name(&self, method: &MethodDefinition<'a>) -> String {
        self.key(&method.key, method.computed)
    }

    /// Whether the method only declares one of several forms of the next one.
    fn is_overload(&self, method: &MethodDefinition<'a>, next: Option<&ClassElement<'a>>) -> bool {
        let Some(ClassElement::MethodDefinition(next)) = next else {
            return false;
        };
        method.value.body.is_none()
            && method.r#type != MethodDefinitionType::TSAbstractMethodDefinition
            && next.kind == MethodDefinitionKind::Method
            && self.method_name(next) == self.method_name(method)
    }

    /// The names of the parameters, `None` when one is taken apart.
    fn parameter_names(&self, parameters: &FormalParameters<'a>, has_this: bool) -> Option<Vec<&'a str>> {
        let name = |pattern: &BindingPattern<'a>| match pattern {
            BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
            _ => None,
        };
        let items = parameters.items.iter().map(|parameter| name(&parameter.pattern));
        let rest = parameters.rest.iter().map(|rest| name(&rest.rest.argument));
        let this = has_this.then_some(Some("this"));
        this.into_iter().chain(items).chain(rest).collect()
    }

    fn call(&self, expression: &'a Expression<'a>) -> Option<FieldCall<'a>> {
        let call = match expression {
            Expression::CallExpression(call) => call,
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => call,
                _ => return None,
            },
            _ => return None,
        };
        let (called, _, method) = member(&call.callee)?;
        let (owner, _, field) = member(called)?;
        matches!(owner, Expression::ThisExpression(_)).then(|| FieldCall {
            field: self.text(field),
            method: self.text(method),
            arguments: &call.arguments,
        })
    }

    /// The field that a method hands its call on to unchanged.
    fn forwards_to(&self, method: &'a MethodDefinition<'a>) -> Option<&'a str> {
        let function = &method.value;
        if method.kind != MethodDefinitionKind::Method || method.r#static {
            return None;
        }
        let names = self.parameter_names(&function.params, function.this_param.is_some())?;
        let body = function.body.as_ref().filter(|body| body.directives.is_empty())?;
        let expression = match body.statements.as_slice() {
            [Statement::ReturnStatement(returned)] => returned.argument.as_ref()?,
            [Statement::ExpressionStatement(statement)] => &statement.expression,
            _ => return None,
        };
        let call = self.call(expression)?;
        let passed: Vec<&str> = call
            .arguments
            .iter()
            .map(|argument| self.text(argument.span()))
            .collect();
        (call.method == self.method_name(method) && passed.join(",") == names.join(",")).then_some(call.field)
    }

    fn type_name(&self, annotation: Option<&TSTypeAnnotation<'a>>) -> Option<&'a str> {
        match &annotation?.type_annotation {
            TSType::TSTypeReference(reference) => Some(self.text(reference.type_name.span())),
            _ => None,
        }
    }

    /// The name of the type that a property or a parameter of the constructor says the field has.
    fn declared_type(&self, field: &str) -> Option<&'a str> {
        for element in &self.class.body.body {
            let annotation = match element {
                ClassElement::MethodDefinition(method) if method.kind == MethodDefinitionKind::Constructor => {
                    let parameters = &method.value.params;
                    let is_field = |parameter: &&FormalParameter<'a>| self.text(parameter.pattern.span()) == field;
                    let item = parameters.items.iter().find(is_field);
                    let rest = (parameters.rest.as_ref()).filter(|rest| self.text(rest.rest.argument.span()) == field);
                    if item.is_none() && rest.is_none() {
                        continue;
                    }
                    item.map_or_else(
                        || rest.and_then(|rest| rest.type_annotation.as_deref()),
                        |item| item.type_annotation.as_deref(),
                    )
                }
                ClassElement::PropertyDefinition(property) if self.key(&property.key, property.computed) == field => {
                    property.type_annotation.as_deref()
                }
                ClassElement::AccessorProperty(property) if self.key(&property.key, property.computed) == field => {
                    property.type_annotation.as_deref()
                }
                _ => continue,
            };
            return self.type_name(annotation);
        }
        None
    }

    /// The methods, without those that only hand a call on to a field whose interface the class implements.
    fn methods(&self) -> usize {
        let members = &self.class.body.body;
        let contracts: HashSet<&str> = (self.class.implements.iter())
            .map(|contract| self.text(contract.expression.span()))
            .collect();
        let decorates = |method: &'a MethodDefinition<'a>| {
            !contracts.is_empty()
                && (self.forwards_to(method))
                    .and_then(|field| self.declared_type(field))
                    .is_some_and(|contract| contracts.contains(contract))
        };
        let counts = |(at, member): &(usize, &'a ClassElement<'a>)| match member {
            ClassElement::MethodDefinition(method) => match method.kind {
                MethodDefinitionKind::Constructor => false,
                MethodDefinitionKind::Get | MethodDefinitionKind::Set => true,
                MethodDefinitionKind::Method => !self.is_overload(method, members.get(at + 1)) && !decorates(method),
            },
            _ => false,
        };
        members.iter().enumerate().filter(counts).count()
    }

    /// The fields of an instance, those that parameters of the constructor declare among them.
    fn fields(&self) -> usize {
        let is_property = |parameter: &&FormalParameter| {
            parameter.accessibility.is_some() || parameter.readonly || parameter.r#override
        };
        let of_member = |member: &ClassElement| match member {
            ClassElement::PropertyDefinition(property) => usize::from(!property.r#static),
            ClassElement::AccessorProperty(property) => usize::from(!property.r#static),
            ClassElement::MethodDefinition(method)
                if method.kind == MethodDefinitionKind::Constructor && method.value.body.is_some() =>
            {
                method.value.params.items.iter().filter(is_property).count()
            }
            _ => 0,
        };
        self.class.body.body.iter().map(of_member).sum()
    }
}

fn name(shape: &Shape, at: u32, class: &Class) -> Option<String> {
    let own = class.id.as_ref().map(|id| id.name.to_string());
    own.or_else(|| match shape.parent_kind(at)? {
        AstKind::VariableDeclarator(declarator) => match &declarator.id {
            BindingPattern::BindingIdentifier(id) => Some(id.name.to_string()),
            _ => None,
        },
        _ => None,
    })
}

/// The classes of a file in the order they start.
pub fn measures(shape: &Shape) -> Vec<Measure> {
    let measure = |(at, node): (usize, &crate::typescript::tree::Node)| {
        let AstKind::Class(class) = node.kind else {
            return None;
        };
        let at = at as u32;
        let reader = Reader { shape, class };
        let base = class
            .heritage
            .as_ref()
            .map(|heritage| shape.text(heritage.expression.span()));
        Some(Measure {
            name: name(shape, at, class),
            line: shape.file.lines.line(shape.start(at)) as usize,
            methods: reader.methods(),
            fields: reader.fields(),
            extends: base.is_some(),
            base: base.filter(|base| NAME_PATH.is_match(base)).map(String::from),
        })
    };
    shape.tree.nodes.iter().enumerate().filter_map(measure).collect()
}
