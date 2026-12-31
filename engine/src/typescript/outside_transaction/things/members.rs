use super::eval::key_name;
use super::{Callable, Env, Library, Thing, World};
use oxc_ast::ast::{Class, ClassElement};
use oxc_span::GetSpan;
use std::rc::Rc;

impl<'a> World<'_, 'a> {
    pub fn member(&mut self, object: Thing<'a>, name: &str, env: &Env<'a>, depth: usize) -> Thing<'a> {
        if depth > 24 {
            return Thing::Unknown("deep".to_string());
        }
        match object {
            Thing::Client(client) => match (client.library, name) {
                (Some(Library::TypeOrm), "manager") => Thing::Manager(client.source.clone()),
                (Some(Library::Sequelize), "models") => Thing::Registry(client),
                _ => Thing::Part(client),
            },
            Thing::Part(client) => Thing::Part(client),
            Thing::Repository(source, _) | Thing::Runner(source) if name == "manager" => Thing::Manager(source),
            Thing::Registry(client) => match name {
                "sequelize" => Thing::Client(client),
                "models" => Thing::Registry(client),
                _ => Thing::Model(name.to_string()),
            },
            Thing::Instance(module, class) => self.field(module, class, name, env, depth),
            Thing::Class(module, class) => match self.class_value(module, class) {
                Some(found) => found,
                None => self.method(module, class, name, true),
            },
            Thing::Object(module, object) => self.property(module, object, name, env, depth),
            Thing::Namespace(module) => {
                use crate::typescript::value_flow::Exported;
                match self.project.find(module, name, 0) {
                    Some(Exported::Here(at, local)) if local == "*" => Thing::Namespace(at),
                    Some(Exported::Here(at, local)) => self.top(at, &local, depth + 1),
                    _ => {
                        let default = self.top(module, "exports default", depth + 1);
                        match default {
                            Thing::Unknown(_) => Thing::Unknown(format!("ns:{module}.{name}")),
                            found => self.member(found, name, env, depth + 1),
                        }
                    }
                }
            }
            Thing::Package(source, path) => Thing::Package(source, format!("{path}.{name}")),
            Thing::Unknown(path) => Thing::Unknown(format!("{path}.{name}")),
            Thing::Missing => Thing::Missing,
            _ => Thing::Unknown(format!("member.{name}")),
        }
    }

    fn property(
        &mut self,
        module: usize,
        object: &'a oxc_ast::ast::ObjectExpression<'a>,
        name: &str,
        env: &Env<'a>,
        depth: usize,
    ) -> Thing<'a> {
        use oxc_ast::ast::ObjectPropertyKind;
        for property in object.properties.iter().rev() {
            match property {
                ObjectPropertyKind::ObjectProperty(property) if key_name(&property.key) == Some(name) => {
                    let found = self.eval(module, &property.value, env, depth + 1);
                    return match found {
                        Thing::Function(at, callable, None) => {
                            Thing::Function(at, callable, Some(Rc::new(Thing::Object(module, object))))
                        }
                        found => found,
                    };
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let inner = self.eval(module, &spread.argument, env, depth + 1);
                    let found = self.member(inner, name, env, depth + 1);
                    if !matches!(found, Thing::Unknown(_)) {
                        return found;
                    }
                }
                ObjectPropertyKind::ObjectProperty(_) => {}
            }
        }
        Thing::Unknown(format!("object:{module}:{}.{name}", object.span().start))
    }

    fn method(&mut self, module: usize, class: &'a Class<'a>, name: &str, is_static: bool) -> Thing<'a> {
        for (at, class) in self.lineage(module, class).chain {
            for element in &class.body.body {
                if let ClassElement::MethodDefinition(method) = element
                    && method.r#static == is_static
                    && key_name(&method.key) == Some(name)
                {
                    let this = Thing::Instance(module, class);
                    return Thing::Function(at, Callable::Function(&method.value), Some(Rc::new(this)));
                }
            }
        }
        Thing::Unknown(format!("static.{name}"))
    }

    fn constructed(
        &mut self,
        module: usize,
        class: &'a Class<'a>,
        name: &str,
        env: &Env<'a>,
        depth: usize,
    ) -> Option<Thing<'a>> {
        let constructor = class.body.body.iter().find_map(|element| match element {
            ClassElement::MethodDefinition(method) if method.kind.is_constructor() => Some(&method.value),
            _ => None,
        })?;
        let found = self.assigned(module, constructor, name, env, depth)?;
        let made = self
            .client_of(&found)
            .is_some_and(|client| client.id.starts_with("site:"));
        made.then_some(found)
    }

    fn field(&mut self, module: usize, class: &'a Class<'a>, name: &str, env: &Env<'a>, depth: usize) -> Thing<'a> {
        let lineage = self.lineage(module, class);
        for &(at, current) in &lineage.chain {
            for element in &current.body.body {
                match element {
                    ClassElement::PropertyDefinition(property) if key_name(&property.key) == Some(name) => {
                        if property.value.is_none()
                            && property.decorators.is_empty()
                            && let Some(made) = self.constructed(at, current, name, env, depth)
                        {
                            return made;
                        }
                        let annotation = property.type_annotation.as_deref().map(|found| &found.type_annotation);
                        if let Some(found) = self.annotated(at, &property.decorators, annotation, depth) {
                            return found;
                        }
                        return match &property.value {
                            Some(value) => self.eval(at, value, env, depth + 1),
                            None => Thing::Unknown(format!("field:{at}:{}.{name}", current.span.start)),
                        };
                    }
                    ClassElement::MethodDefinition(method) if method.kind.is_constructor() => {
                        let parameter = method.value.params.items.iter().find(|parameter| {
                            (parameter.accessibility.is_some() || parameter.readonly)
                                && parameter
                                    .pattern
                                    .get_binding_identifier()
                                    .is_some_and(|id| id.name == name)
                        });
                        if let Some(parameter) = parameter {
                            return self.injected(at, parameter, depth).unwrap_or_else(|| {
                                Thing::Unknown(format!("field:{at}:{}.{name}", current.span.start))
                            });
                        }
                        if let Some(found) = self.assigned(at, &method.value, name, env, depth) {
                            return found;
                        }
                    }
                    ClassElement::MethodDefinition(method) if key_name(&method.key) == Some(name) => {
                        let this = Thing::Instance(module, class);
                        return Thing::Function(at, Callable::Function(&method.value), Some(Rc::new(this)));
                    }
                    _ => {}
                }
            }
        }
        if let Some(client) = lineage.client {
            return Thing::Part(client);
        }
        if let Some(Thing::Repository(source, entity)) = lineage
            .chain
            .iter()
            .find_map(|&(at, class)| self.repository_base(at, class))
        {
            return match name {
                "manager" => Thing::Manager(source),
                _ => Thing::Repository(source, entity),
            };
        }
        Thing::Unknown(format!("field:{module}:{}.{name}", class.span.start))
    }
}
