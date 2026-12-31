use super::packages::text_of;
use super::{At, Client, Library, Source, Thing, World};
use oxc_ast::ast::{CallExpression, Decorator, Expression, FormalParameter, TSType, TSTypeName};
use std::rc::Rc;

fn decorated<'a>(list: &'a [Decorator<'a>], name: &str) -> Option<&'a CallExpression<'a>> {
    list.iter()
        .find_map(|decorator| match decorator.expression.get_inner_expression() {
            Expression::CallExpression(call) => {
                matches!(call.callee.get_inner_expression(), Expression::Identifier(id) if id.name == name)
                    .then_some(&**call)
            }
            _ => None,
        })
}

fn text_at<'a>(call: &'a CallExpression<'a>, index: usize) -> Option<&'a str> {
    call.arguments
        .get(index)
        .and_then(|given| given.as_expression())
        .and_then(text_of)
}

fn source_at(call: &CallExpression, index: usize) -> Source {
    text_at(call, index).map_or(Source::Default, |name| match name {
        "default" => Source::Default,
        name => Source::Named(name.to_string()),
    })
}

fn data_source<'a>(source: Source) -> Thing<'a> {
    let mut client = (*Client::new(Some(Library::TypeOrm), "typeorm".to_string())).clone();
    client.source = source;
    Thing::Client(Rc::new(client))
}

fn library_type<'a>(name: &str, from: &str) -> Option<Thing<'a>> {
    let by_type = |library: Library| Some(Thing::Client(Client::new(Some(library), format!("type:{name}"))));
    match name {
        "PrismaClient" => by_type(Library::Prisma),
        "Knex" => by_type(Library::Knex),
        "Kysely" => by_type(Library::Kysely),
        "Sequelize" if from.contains("sequelize") => by_type(Library::Sequelize),
        "DataSource" if from == "typeorm" => by_type(Library::TypeOrm),
        "EntityManager" if from == "typeorm" => Some(Thing::Manager(Source::Default)),
        "EntityManager" | "SqlEntityManager" if from.starts_with("@mikro-orm") => by_type(Library::Mikro),
        _ => None,
    }
}

impl<'a> World<'_, 'a> {
    pub fn injected(&mut self, at: At<'_, 'a>, parameter: &'a FormalParameter<'a>) -> Option<Thing<'a>> {
        let annotation = parameter.type_annotation.as_deref().map(|found| &found.type_annotation);
        self.annotated(at, &parameter.decorators, annotation)
    }

    pub fn annotated(
        &mut self,
        at: At<'_, 'a>,
        decorators: &'a [Decorator<'a>],
        annotation: Option<&'a TSType<'a>>,
    ) -> Option<Thing<'a>> {
        self.decorated_as(at.module, decorators)
            .or_else(|| self.typed_as(at, annotation?))
    }

    fn decorated_as(&self, module: usize, decorators: &'a [Decorator<'a>]) -> Option<Thing<'a>> {
        if let Some(call) = decorated(decorators, "InjectRepository") {
            let entity = text_at(call, 0).unwrap_or_default();
            return Some(Thing::Repository(source_at(call, 1), entity.to_string()));
        }
        if let Some(call) = decorated(decorators, "InjectEntityManager") {
            return Some(Thing::Manager(source_at(call, 0)));
        }
        if let Some(call) = decorated(decorators, "InjectDataSource") {
            return Some(data_source(source_at(call, 0)));
        }
        let import = self.module(module).imports.get("InjectModel").cloned();
        if import.is_some_and(|import| import.source.contains("mongoose")) {
            return None;
        }
        let call = decorated(decorators, "InjectModel")?;
        Some(Thing::Model(text_at(call, 0).unwrap_or_default().to_string()))
    }

    fn typed_as(&mut self, at: At<'_, 'a>, annotation: &'a TSType<'a>) -> Option<Thing<'a>> {
        let TSType::TSTypeReference(reference) = annotation else {
            return None;
        };
        let TSTypeName::IdentifierReference(id) = &reference.type_name else {
            return None;
        };
        let name = id.name.as_str();
        let current = self.module(at.module);
        let from = current.imports.get(name).map(|import| import.source.clone());
        if let Some(found) = library_type(name, from.as_deref().unwrap_or_default()) {
            return Some(found);
        }
        let found = if from.is_some() {
            self.imported(at.module, name, at.depth + 1)
        } else if current.tops.contains_key(name) {
            self.top(at.module, name, at.depth + 1)
        } else {
            return None;
        };
        match found {
            Thing::Class(module, class) => Some(Thing::Instance(module, class)),
            _ => None,
        }
    }
}
