use super::{At, Client, Env, Library, Source, Thing, World};
use crate::typescript::syntax::key_name;
use oxc_ast::ast::{Class, ClassElement, Expression, Statement, TSType, TSTypeName};
use std::rc::Rc;

const MAX_PARENTS: usize = 6;

pub struct Members<'a> {
    pub client: Option<Rc<Client>>,
    pub record: bool,
    pub model: bool,
    pub chain: Vec<(usize, &'a Class<'a>)>,
}

impl<'a> Members<'a> {
    fn extends(&mut self, (module, class): (usize, &'a Class<'a>), source: &str, name: &str) {
        if name == "PrismaClient" {
            let id = format!("class:{module}:{}", class.span.start);
            self.client = Some(Client::new(Some(Library::Prisma), id));
        }
        self.record = source == "typeorm" && name == "BaseEntity";
        self.model = name == "Model" && source.contains("sequelize");
    }
}

fn declares<'a>(element: &'a ClassElement<'a>, name: &str) -> bool {
    let key = match element {
        ClassElement::MethodDefinition(found) => &found.key,
        ClassElement::PropertyDefinition(found) => &found.key,
        _ => return false,
    };
    key_name(key).as_deref() == Some(name)
}

fn assigned_to<'a>(statement: &'a Statement<'a>, name: &str) -> Option<(&'a Expression<'a>, &'a Expression<'a>)> {
    let Statement::ExpressionStatement(statement) = statement else {
        return None;
    };
    let Expression::AssignmentExpression(assigned) = &statement.expression else {
        return None;
    };
    let target = assigned.left.as_member_expression()?;
    let named = target.static_property_name().and_then(oxc_str::JSStr::as_str) == Some(name);
    named.then_some((target.object(), &assigned.right))
}

fn entity_argument(class: &Class) -> String {
    let heritage = class.heritage.as_ref();
    let list = heritage.and_then(|heritage| heritage.type_arguments.as_ref());
    let Some(TSType::TSTypeReference(found)) = list.and_then(|list| list.params.first()) else {
        return String::new();
    };
    match &found.type_name {
        TSTypeName::IdentifierReference(id) => id.name.to_string(),
        _ => String::new(),
    }
}

impl<'a> World<'_, 'a> {
    pub fn lineage(&mut self, module: usize, class: &'a Class<'a>) -> Members<'a> {
        let mut found = Members {
            client: None,
            record: false,
            model: false,
            chain: vec![(module, class)],
        };
        let (mut module, mut class) = (module, class);
        for _ in 0..MAX_PARENTS {
            match self.parent(module, class) {
                Thing::Class(at, parent) => {
                    found.chain.push((at, parent));
                    (module, class) = (at, parent);
                }
                Thing::Package(source, name) => {
                    found.extends((module, class), &source, &name);
                    break;
                }
                _ => break,
            }
        }
        found
    }

    fn parent(&mut self, module: usize, class: &'a Class<'a>) -> Thing<'a> {
        let Some(heritage) = &class.heritage else {
            return Thing::Missing;
        };
        let env = Env::new();
        let at = At {
            module,
            env: &env,
            depth: 1,
        };
        self.eval(at, &heritage.expression)
    }

    pub fn inherited_repository(&mut self, module: usize, class: &'a Class<'a>, method: &str) -> Option<Thing<'a>> {
        let chain = self.lineage(module, class).chain;
        let mut elements = chain.iter().flat_map(|(_, class)| &class.body.body);
        if elements.any(|element| declares(element, method)) {
            return None;
        }
        chain.iter().find_map(|&(at, class)| self.repository_base(at, class))
    }

    pub fn class_value(&mut self, module: usize, class: &'a Class<'a>) -> Option<Thing<'a>> {
        let lineage = self.lineage(module, class);
        let name = class.id.as_ref().map_or_else(String::new, |id| id.name.to_string());
        if lineage.record {
            return Some(Thing::Record(name));
        }
        lineage.model.then_some(Thing::Model(name))
    }

    pub fn repository_base(&mut self, module: usize, class: &'a Class<'a>) -> Option<Thing<'a>> {
        let Thing::Package(source, name) = self.parent(module, class) else {
            return None;
        };
        if source != "typeorm" || name != "Repository" {
            return None;
        }
        let text = self.module(module).text;
        let body = text.get(class.span.start as usize..class.span.end as usize)?;
        let shown = body.contains("createEntityManager(") || body.contains(".manager)");
        shown.then(|| Thing::Repository(Source::Default, entity_argument(class)))
    }

    pub fn assigned(
        &mut self,
        at: At<'_, 'a>,
        constructor: &'a oxc_ast::ast::Function<'a>,
        name: &str,
    ) -> Option<Thing<'a>> {
        let body = constructor.body.as_ref()?;
        let value = body.statements.iter().find_map(|statement| {
            let (object, value) = assigned_to(statement, name)?;
            matches!(object, Expression::ThisExpression(_)).then_some(value)
        })?;
        Some(self.eval(at.deeper(), value))
    }

    pub fn registry(&mut self, at: At<'_, 'a>, name: &str, init: &'a Expression<'a>) -> Option<Thing<'a>> {
        if !matches!(init.get_inner_expression(), Expression::ObjectExpression(_)) {
            return None;
        }
        let current = self.module(at.module);
        let value = current.program.body.iter().find_map(|statement| {
            let (object, value) = assigned_to(statement, "sequelize")?;
            matches!(object, Expression::Identifier(id) if id.name == name).then_some(value)
        })?;
        match self.eval(at.deeper(), value) {
            Thing::Client(client) => Some(Thing::Registry(client)),
            _ => None,
        }
    }

    pub fn client_of(&mut self, thing: &Thing<'a>) -> Option<Rc<Client>> {
        match thing {
            Thing::Client(client) | Thing::Part(client) | Thing::Registry(client) => Some(client.clone()),
            Thing::Instance(module, class) => self.lineage(*module, class).client,
            Thing::Unknown(path) => Some(Client::new(None, path.clone())),
            _ => None,
        }
    }
}
