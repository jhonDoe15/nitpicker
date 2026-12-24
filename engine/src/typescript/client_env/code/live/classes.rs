//! What runs of a class when code calls some of its methods.
use super::super::reads::key_text;
use super::{Live, Want};
use oxc_ast::AstKind;
use oxc_ast::ast::{Class, ClassElement, MethodDefinitionKind, PropertyKey};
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
            !matches!(property.value.as_ref(), Some(oxc_ast::ast::Expression::ArrowFunctionExpression(_)))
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
        let mut taken: Vec<Span> =
            elements.iter().filter(|element| is_setup(element)).map(|element| element.span()).collect();
        let setup = taken.clone();
        for span in setup {
            queue.extend(self.used_by_itself(span));
        }
        while let Some(name) = queue.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            let is_own = elements.iter().any(|element| name_of(element).as_deref() == Some(name.as_str()));
            if let Some(parent) = class.heritage.as_ref().filter(|_| !is_own) {
                let members = vec![name.clone()];
                self.value(&parent.expression, &Want { members, ..want.clone() });
            }
            for element in elements.iter().filter(|element| name_of(element).as_deref() == Some(name.as_str())) {
                queue.extend(self.used_by_itself(element.span()));
                taken.push(element.span());
            }
        }
        for span in taken {
            self.regions.push((span, false));
        }
    }

    /// The members that code of the class reaches through `this`.
    fn used_by_itself(&self, span: Span) -> Vec<String> {
        let members = self.module.within(span).filter_map(|(_, kind)| match kind {
            AstKind::StaticMemberExpression(member)
                if matches!(member.object.without_parentheses(), oxc_ast::ast::Expression::ThisExpression(_)) =>
            {
                Some(member.property.name.to_string())
            }
            AstKind::PrivateFieldExpression(member)
                if matches!(member.object.without_parentheses(), oxc_ast::ast::Expression::ThisExpression(_)) =>
            {
                Some(format!("#{}", member.field.name))
            }
            _ => None,
        });
        members.collect()
    }
}
