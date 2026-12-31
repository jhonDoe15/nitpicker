use super::{At, Callable, Client, Library, Members, Thing, World};
use crate::typescript::syntax::key_name;
use oxc_ast::ast::{Class, ClassElement, ObjectExpression, ObjectPropertyKind, PropertyDefinition};
use oxc_span::GetSpan;
use std::rc::Rc;

type Declared<'a> = (usize, &'a Class<'a>);

struct Sought<'s, 'a> {
    name: &'s str,
    owner: usize,
    class: &'a Class<'a>,
}

impl<'a> Sought<'_, 'a> {
    fn unset(&self, module: usize) -> Thing<'a> {
        Thing::Unknown(format!("field:{module}:{}.{}", self.class.span.start, self.name))
    }

    fn method(&self, module: usize, function: Callable<'a>) -> Thing<'a> {
        let this = Thing::Instance(self.owner, self.class);
        Thing::Function(module, function, Some(Rc::new(this)))
    }
}

fn named<'a>(element: &'a ClassElement<'a>, name: &str) -> bool {
    let key = match element {
        ClassElement::MethodDefinition(method) => &method.key,
        ClassElement::PropertyDefinition(property) => &property.key,
        _ => return false,
    };
    key_name(key).as_deref() == Some(name)
}

fn static_method<'a>(element: &'a ClassElement<'a>, name: &str) -> Option<Callable<'a>> {
    let ClassElement::MethodDefinition(method) = element else {
        return None;
    };
    (method.r#static && named(element, name)).then_some(Callable::Declared(&method.value))
}

fn of_client<'a>(client: Rc<Client>, name: &str) -> Thing<'a> {
    match (client.library, name) {
        (Some(Library::TypeOrm), "manager") => Thing::Manager(client.source.clone()),
        (Some(Library::Sequelize), "models") => Thing::Registry(client),
        _ => Thing::Part(client),
    }
}

fn of_registry<'a>(client: Rc<Client>, name: &str) -> Thing<'a> {
    match name {
        "sequelize" => Thing::Client(client),
        "models" => Thing::Registry(client),
        _ => Thing::Model(name.to_string()),
    }
}

fn beyond<'a>(object: Thing<'a>, name: &str) -> Thing<'a> {
    match object {
        Thing::Package(source, path) => Thing::Package(source, format!("{path}.{name}")),
        Thing::Unknown(path) => Thing::Unknown(format!("{path}.{name}")),
        Thing::Missing => Thing::Missing,
        _ => Thing::Unknown(format!("member.{name}")),
    }
}

impl<'a> World<'_, 'a> {
    pub fn member(&mut self, at: At<'_, 'a>, object: Thing<'a>, name: &str) -> Thing<'a> {
        if at.depth > 24 {
            return Thing::Unknown("deep".to_string());
        }
        match object {
            Thing::Client(client) => of_client(client, name),
            Thing::Part(client) => Thing::Part(client),
            Thing::Repository(source, _) | Thing::Runner(source) if name == "manager" => Thing::Manager(source),
            Thing::Registry(client) => of_registry(client, name),
            Thing::Instance(module, class) => self.field(at, (module, class), name),
            Thing::Class(module, class) => self
                .class_value(module, class)
                .unwrap_or_else(|| self.method((module, class), name)),
            Thing::Object(module, object) => self.property(at.within(module), object, name),
            Thing::Namespace(module) => self.namespaced(at.within(module), name),
            other => beyond(other, name),
        }
    }

    fn namespaced(&mut self, at: At<'_, 'a>, name: &str) -> Thing<'a> {
        if let Some(found) = self.exported(at.module, name, at.depth) {
            return found;
        }
        match self.top(at.module, "exports default", at.depth + 1) {
            Thing::Unknown(_) => Thing::Unknown(format!("ns:{}.{name}", at.module)),
            found => self.member(at.deeper(), found, name),
        }
    }

    fn property(&mut self, at: At<'_, 'a>, object: &'a ObjectExpression<'a>, name: &str) -> Thing<'a> {
        let mut properties = object.properties.iter().rev();
        let found = properties.find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) if key_name(&property.key).as_deref() == Some(name) => {
                let value = self.eval(at.deeper(), &property.value);
                Some(bound_to(value, at.module, object))
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let inner = self.eval(at.deeper(), &spread.argument);
                let found = self.member(at.deeper(), inner, name);
                (!matches!(found, Thing::Unknown(_))).then_some(found)
            }
            ObjectPropertyKind::ObjectProperty(_) => None,
        });
        found.unwrap_or_else(|| Thing::Unknown(format!("object:{}:{}.{name}", at.module, object.span().start)))
    }

    fn method(&mut self, (module, class): Declared<'a>, name: &str) -> Thing<'a> {
        let chain = self.lineage(module, class).chain;
        let found = chain.into_iter().find_map(|(at, class)| {
            let mut elements = class.body.body.iter();
            let function = elements.find_map(|element| static_method(element, name))?;
            let sought = Sought {
                name,
                owner: module,
                class,
            };
            Some(sought.method(at, function))
        });
        found.unwrap_or_else(|| Thing::Unknown(format!("static.{name}")))
    }

    fn field(&mut self, at: At<'_, 'a>, (module, class): Declared<'a>, name: &str) -> Thing<'a> {
        let lineage = self.lineage(module, class);
        let found = lineage.chain.iter().find_map(|&(declared_in, current)| {
            let sought = Sought {
                name,
                owner: module,
                class: current,
            };
            let mut elements = current.body.body.iter();
            elements.find_map(|element| self.element(at.within(declared_in), &sought, element))
        });
        let sought = Sought {
            name,
            owner: module,
            class,
        };
        found.unwrap_or_else(|| self.inherited(&lineage, &sought))
    }

    fn element(&mut self, at: At<'_, 'a>, sought: &Sought<'_, 'a>, element: &'a ClassElement<'a>) -> Option<Thing<'a>> {
        match element {
            ClassElement::PropertyDefinition(property) if named(element, sought.name) => {
                Some(self.declared_field(at, sought, property))
            }
            ClassElement::MethodDefinition(method) if method.kind.is_constructor() => {
                self.constructor_field(at, sought, &method.value)
            }
            ClassElement::MethodDefinition(method) if named(element, sought.name) => {
                Some(sought.method(at.module, Callable::Declared(&method.value)))
            }
            _ => None,
        }
    }

    fn declared_field(
        &mut self,
        at: At<'_, 'a>,
        sought: &Sought<'_, 'a>,
        property: &'a PropertyDefinition<'a>,
    ) -> Thing<'a> {
        if property.value.is_none()
            && property.decorators.is_empty()
            && let Some(made) = self.constructed(at, sought.class, sought.name)
        {
            return made;
        }
        let annotation = property.type_annotation.as_deref().map(|found| &found.type_annotation);
        if let Some(found) = self.annotated(at, &property.decorators, annotation) {
            return found;
        }
        match &property.value {
            Some(value) => self.eval(at.deeper(), value),
            None => sought.unset(at.module),
        }
    }

    fn constructor_field(
        &mut self,
        at: At<'_, 'a>,
        sought: &Sought<'_, 'a>,
        constructor: &'a oxc_ast::ast::Function<'a>,
    ) -> Option<Thing<'a>> {
        let parameter = constructor.params.items.iter().find(|parameter| {
            (parameter.accessibility.is_some() || parameter.readonly)
                && parameter
                    .pattern
                    .get_binding_identifier()
                    .is_some_and(|id| id.name == sought.name)
        });
        match parameter {
            Some(parameter) => Some(self.injected(at, parameter).unwrap_or_else(|| sought.unset(at.module))),
            None => self.assigned(at, constructor, sought.name),
        }
    }

    fn constructed(&mut self, at: At<'_, 'a>, class: &'a Class<'a>, name: &str) -> Option<Thing<'a>> {
        let constructor = class.body.body.iter().find_map(|element| match element {
            ClassElement::MethodDefinition(method) if method.kind.is_constructor() => Some(&method.value),
            _ => None,
        })?;
        let found = self.assigned(at, constructor, name)?;
        let client = self.client_of(&found);
        client
            .is_some_and(|client| client.id.starts_with("site:"))
            .then_some(found)
    }

    fn inherited(&mut self, lineage: &Members<'a>, sought: &Sought<'_, 'a>) -> Thing<'a> {
        if let Some(client) = &lineage.client {
            return Thing::Part(client.clone());
        }
        let mut chain = lineage.chain.iter();
        match chain.find_map(|&(at, class)| self.repository_base(at, class)) {
            Some(Thing::Repository(source, _)) if sought.name == "manager" => Thing::Manager(source),
            Some(Thing::Repository(source, entity)) => Thing::Repository(source, entity),
            _ => sought.unset(sought.owner),
        }
    }
}

fn bound_to<'a>(value: Thing<'a>, module: usize, object: &'a ObjectExpression<'a>) -> Thing<'a> {
    match value {
        Thing::Function(at, callable, None) => {
            Thing::Function(at, callable, Some(Rc::new(Thing::Object(module, object))))
        }
        found => found,
    }
}
