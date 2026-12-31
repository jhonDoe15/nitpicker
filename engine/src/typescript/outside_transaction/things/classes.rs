use super::eval::key_name;
use super::packages::text_of;
use super::{Client, Env, Library, Source, Thing, World};
use oxc_ast::ast::{Class, ClassElement, Decorator, Expression, FormalParameter, Statement, TSType, TSTypeName};
use std::rc::Rc;

const MAX_PARENTS: usize = 6;

fn decorated<'a>(list: &'a [Decorator<'a>], name: &str) -> Option<&'a oxc_ast::ast::CallExpression<'a>> {
    list.iter()
        .find_map(|decorator| match decorator.expression.get_inner_expression() {
            Expression::CallExpression(call) => {
                matches!(call.callee.get_inner_expression(), Expression::Identifier(id) if id.name == name)
                    .then_some(&**call)
            }
            _ => None,
        })
}

pub struct Members<'a> {
    pub client: Option<Rc<Client>>,
    pub record: bool,
    pub model: bool,
    pub chain: Vec<(usize, &'a Class<'a>)>,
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
            let Some(heritage) = &class.heritage else { break };
            match self.eval(module, &heritage.expression, &Env::new(), 1) {
                Thing::Class(at, parent) => {
                    found.chain.push((at, parent));
                    (module, class) = (at, parent);
                }
                Thing::Package(source, name) => {
                    if name == "PrismaClient" {
                        let id = format!("class:{module}:{}", class.span.start);
                        found.client = Some(Client::new(Some(Library::Prisma), id));
                    }
                    found.record = source == "typeorm" && name == "BaseEntity";
                    found.model = name == "Model" && source.contains("sequelize");
                    break;
                }
                _ => break,
            }
        }
        found
    }

    pub fn inherited_repository(&mut self, module: usize, class: &'a Class<'a>, method: &str) -> Option<Thing<'a>> {
        let chain = self.lineage(module, class).chain;
        let declared = chain.iter().any(|(_, class)| {
            class.body.body.iter().any(|element| match element {
                ClassElement::MethodDefinition(found) => key_name(&found.key) == Some(method),
                ClassElement::PropertyDefinition(found) => key_name(&found.key) == Some(method),
                _ => false,
            })
        });
        if declared {
            return None;
        }
        chain.iter().find_map(|&(at, class)| self.repository_base(at, class))
    }

    pub fn class_value(&mut self, module: usize, class: &'a Class<'a>) -> Option<Thing<'a>> {
        let lineage = self.lineage(module, class);
        let name = class.id.as_ref().map(|id| id.name.to_string()).unwrap_or_default();
        if lineage.record {
            return Some(Thing::Record(name));
        }
        lineage.model.then_some(Thing::Model(name))
    }

    pub fn repository_base(&mut self, module: usize, class: &'a Class<'a>) -> Option<Thing<'a>> {
        let heritage = class.heritage.as_ref()?;
        let entity = heritage.type_arguments.as_ref().and_then(|list| list.params.first());
        let entity = match entity {
            Some(TSType::TSTypeReference(found)) => match &found.type_name {
                TSTypeName::IdentifierReference(id) => id.name.to_string(),
                _ => String::new(),
            },
            _ => String::new(),
        };
        match self.eval(module, &heritage.expression, &Env::new(), 1) {
            Thing::Package(source, name) if source == "typeorm" && name == "Repository" => {
                let text = self.module(module).text;
                let body = &text[class.span.start as usize..class.span.end as usize];
                let shown = body.contains("createEntityManager(") || body.contains(".manager)");
                shown.then_some(Thing::Repository(Source::Default, entity))
            }
            _ => None,
        }
    }

    pub fn assigned(
        &mut self,
        module: usize,
        constructor: &'a oxc_ast::ast::Function<'a>,
        name: &str,
        env: &Env<'a>,
        depth: usize,
    ) -> Option<Thing<'a>> {
        let body = constructor.body.as_ref()?;
        let value = body.statements.iter().find_map(|statement| {
            let Statement::ExpressionStatement(statement) = statement else {
                return None;
            };
            let Expression::AssignmentExpression(assigned) = &statement.expression else {
                return None;
            };
            let target = assigned.left.as_member_expression()?;
            let own = matches!(target.object(), Expression::ThisExpression(_));
            (own && target.static_property_name().and_then(|found| found.as_str()) == Some(name))
                .then_some(&assigned.right)
        })?;
        Some(self.eval(module, value, env, depth + 1))
    }

    pub fn injected(&mut self, module: usize, parameter: &'a FormalParameter<'a>, depth: usize) -> Option<Thing<'a>> {
        let annotation = parameter.type_annotation.as_deref().map(|found| &found.type_annotation);
        self.annotated(module, &parameter.decorators, annotation, depth)
    }

    pub fn annotated(
        &mut self,
        module: usize,
        decorators: &'a [Decorator<'a>],
        annotation: Option<&'a TSType<'a>>,
        depth: usize,
    ) -> Option<Thing<'a>> {
        let source_at = |call: &oxc_ast::ast::CallExpression, index: usize| {
            let named = call
                .arguments
                .get(index)
                .and_then(|given| given.as_expression())
                .and_then(text_of);
            named.map_or(Source::Default, |name| match name {
                "default" => Source::Default,
                name => Source::Named(name.to_string()),
            })
        };
        let first = |call: &'a oxc_ast::ast::CallExpression<'a>| {
            call.arguments
                .first()
                .and_then(|given| given.as_expression())
                .and_then(text_of)
                .unwrap_or_default()
        };
        if let Some(call) = decorated(decorators, "InjectRepository") {
            return Some(Thing::Repository(source_at(call, 1), first(call).to_string()));
        }
        if let Some(call) = decorated(decorators, "InjectEntityManager") {
            return Some(Thing::Manager(source_at(call, 0)));
        }
        if let Some(call) = decorated(decorators, "InjectDataSource") {
            let source = source_at(call, 0);
            let mut client = (*Client::new(Some(Library::TypeOrm), "typeorm".to_string())).clone();
            client.source = source;
            return Some(Thing::Client(Rc::new(client)));
        }
        let mongoose = |world: &Self| {
            let import = world.module(module).imports.get("InjectModel").cloned();
            import.is_some_and(|import| import.source.contains("mongoose"))
        };
        if let Some(call) = decorated(decorators, "InjectModel").filter(|_| !mongoose(self)) {
            return Some(Thing::Model(first(call).to_string()));
        }
        let TSType::TSTypeReference(reference) = annotation? else {
            return None;
        };
        let TSTypeName::IdentifierReference(id) = &reference.type_name else {
            return None;
        };
        let name = id.name.as_str();
        let by_type = |library: Library| Some(Thing::Client(Client::new(Some(library), format!("type:{name}"))));
        let current = self.module(module);
        let from = current
            .imports
            .get(name)
            .map(|import| import.source.clone())
            .unwrap_or_default();
        match name {
            "PrismaClient" => by_type(Library::Prisma),
            "Knex" => by_type(Library::Knex),
            "Kysely" => by_type(Library::Kysely),
            "Sequelize" if from.contains("sequelize") => by_type(Library::Sequelize),
            "DataSource" if from == "typeorm" => by_type(Library::TypeOrm),
            "EntityManager" if from == "typeorm" => Some(Thing::Manager(Source::Default)),
            "EntityManager" | "SqlEntityManager" if from.starts_with("@mikro-orm") => by_type(Library::Mikro),
            _ => {
                if !current.imports.contains_key(name) && !current.tops.contains_key(name) {
                    return None;
                }
                let found = match current.imports.contains_key(name) {
                    true => self.imported(module, name, depth + 1),
                    false => self.top(module, name, depth + 1),
                };
                match found {
                    Thing::Class(at, class) => Some(Thing::Instance(at, class)),
                    _ => None,
                }
            }
        }
    }

    pub fn registry(
        &mut self,
        module: usize,
        name: &str,
        init: &'a Expression<'a>,
        env: &Env<'a>,
        depth: usize,
    ) -> Option<Thing<'a>> {
        if !matches!(init.get_inner_expression(), Expression::ObjectExpression(_)) {
            return None;
        }
        let current = self.module(module);
        let value = current.program.body.iter().find_map(|statement| {
            let Statement::ExpressionStatement(statement) = statement else {
                return None;
            };
            let Expression::AssignmentExpression(assigned) = &statement.expression else {
                return None;
            };
            let target = assigned.left.as_member_expression()?;
            let own = matches!(target.object(), Expression::Identifier(id) if id.name == name);
            (own && target.static_property_name().and_then(|found| found.as_str()) == Some("sequelize"))
                .then_some(&assigned.right)
        })?;
        match self.eval(module, value, env, depth + 1) {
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
