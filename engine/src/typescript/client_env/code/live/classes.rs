//! What runs of a class when code calls some of its methods.
use super::super::reads::key_text;
use super::{Live, Want};
use oxc_ast::AstKind;
use oxc_ast::ast::{Class, ClassElement, Expression, MethodDefinitionKind, PropertyKey};
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

fn member_name(key: Option<&PropertyKey>) -> Option<String> {
    match key? {
        PropertyKey::PrivateIdentifier(private) => Some(format!("#{}", private.name)),
        other => key_text(other),
    }
}

fn name_of(element: &ClassElement) -> Option<String> {
    member_name(element.property_key())
}

fn is_setup(element: &ClassElement) -> bool {
    match element {
        ClassElement::MethodDefinition(method) => method.kind == MethodDefinitionKind::Constructor,
        ClassElement::PropertyDefinition(property) => {
            !matches!(property.value.as_ref(), Some(Expression::ArrowFunctionExpression(_)))
        }
        ClassElement::StaticBlock(_) => true,
        _ => false,
    }
}

impl<'m, 'b> Live<'m, 'b> {
    pub(super) fn class(&mut self, class: &'b Class<'b>, want: &Want) {
        let Some(wanted) = want.members.first() else {
            return self.regions.push((class.span, false));
        };
        let elements = &class.body.body;
        let mut queue = vec![wanted.clone()];
        let mut seen = HashSet::new();
        let mut taken: Vec<Span> = elements
            .iter()
            .filter(|element| is_setup(element))
            .map(|element| element.span())
            .collect();
        let setup = taken.clone();
        for span in setup {
            queue.extend(self.used_by_itself(span));
        }
        while let Some(name) = queue.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            let is_own = elements
                .iter()
                .any(|element| name_of(element).as_deref() == Some(name.as_str()));
            if let Some(parent) = class.heritage.as_ref().filter(|_| !is_own) {
                let members = vec![name.clone()];
                self.value(
                    &parent.expression,
                    &Want {
                        members,
                        ..want.clone()
                    },
                );
            }
            for element in elements
                .iter()
                .filter(|element| name_of(element).as_deref() == Some(name.as_str()))
            {
                queue.extend(self.used_by_itself(element.span()));
                taken.push(element.span());
            }
        }
        for span in taken {
            self.runs(span);
        }
        self.made(class, wanted, want);
    }

    /// A static member that makes an object of the class, or gives another static member that does.
    fn gives_own(&self, class: &Class, wanted: &str, seen: &mut HashSet<String>) -> bool {
        if !seen.insert(wanted.to_string()) {
            return false;
        }
        let is_class = |expression: &Expression| match expression.get_inner_expression() {
            Expression::Identifier(name) => class.id.as_ref().is_some_and(|id| id.name == name.name),
            other => matches!(other, Expression::ThisExpression(_)),
        };
        class
            .body
            .body
            .iter()
            .filter(|element| name_of(element).as_deref() == Some(wanted))
            .any(|element| {
                let span = match element {
                    ClassElement::MethodDefinition(method) if method.r#static => method.span,
                    ClassElement::PropertyDefinition(property) if property.r#static => property.span,
                    _ => return false,
                };
                self.module.within(span).any(|(_, kind)| match kind {
                    AstKind::NewExpression(new) => is_class(&new.callee),
                    AstKind::StaticMemberExpression(member) => {
                        is_class(&member.object) && self.gives_own(class, member.property.name.as_str(), seen)
                    }
                    _ => false,
                })
            })
    }

    /// `Cart.create().total()` and `Cart.shared.total()`: a static member that gives an object of its own class,
    /// and what is called on that.
    fn made(&mut self, class: &'b Class<'b>, wanted: &str, want: &Want) {
        if want.members.len() > 1 && self.gives_own(class, wanted, &mut HashSet::new()) {
            self.class(
                class,
                &Want {
                    members: want.members[1..].to_vec(),
                    ..want.clone()
                },
            );
        }
    }

    /// The members that code of the class reaches through `this`.
    fn used_by_itself(&self, span: Span) -> Vec<String> {
        let members = self.module.within(span).filter_map(|(_, kind)| match kind {
            AstKind::StaticMemberExpression(member)
                if matches!(member.object.without_parentheses(), Expression::ThisExpression(_)) =>
            {
                Some(member.property.name.to_string())
            }
            AstKind::PrivateFieldExpression(member)
                if matches!(member.object.without_parentheses(), Expression::ThisExpression(_)) =>
            {
                Some(format!("#{}", member.field.name))
            }
            _ => None,
        });
        members.collect()
    }
}
