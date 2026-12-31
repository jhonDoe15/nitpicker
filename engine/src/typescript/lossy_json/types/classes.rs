//! What a class says about a value that is only shaped like it: its fields, and the methods that are not there.
use super::{METHOD, Reading};
use crate::typescript::row_fetches::find::Module;
use oxc_ast::ast::{Class, ClassElement, Expression, MethodDefinitionKind, PropertyKey};

fn name_of(key: &PropertyKey) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(key) => Some(key.name.to_string()),
        PropertyKey::StringLiteral(key) => key.value.as_str().map(str::to_string),
        _ => None,
    }
}

impl Reading {
    pub(super) fn class(&mut self, module: Module, class: &Class, hops: usize) {
        if let Some(Expression::Identifier(base)) = class.heritage.as_ref().map(|found| &found.expression) {
            self.named(module, &base.name, &[], hops);
        }
        for element in &class.body.body {
            match element {
                ClassElement::PropertyDefinition(field) if !field.r#static => {
                    if let (Some(name), Some(written)) = (name_of(&field.key), &field.type_annotation) {
                        self.at(module, name, &written.type_annotation);
                    }
                }
                ClassElement::MethodDefinition(method) if !method.r#static => match method.kind {
                    MethodDefinitionKind::Method => {
                        if let Some(name) = name_of(&method.key) {
                            self.path.push(name);
                            self.add(METHOD);
                            self.path.pop();
                        }
                    }
                    MethodDefinitionKind::Constructor => {
                        for parameter in &method.value.params.items {
                            if parameter.accessibility.is_none() && !parameter.readonly {
                                continue;
                            }
                            let name = parameter.pattern.get_binding_identifier();
                            if let (Some(name), Some(written)) = (name, &parameter.type_annotation) {
                                self.at(module, name.name.to_string(), &written.type_annotation);
                            }
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }
}
