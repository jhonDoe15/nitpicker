use super::{At, Client, Library, Source, Thing, World};
use crate::typescript::outside_transaction::chain::root_of;
use crate::typescript::syntax::key_name;
use oxc_ast::ast::{Argument, CallExpression, Expression, NewExpression, ObjectPropertyKind};
use std::rc::Rc;

const ROWS: &[&str] = &["findByPk", "findOne", "create", "build", "findOrBuild"];

pub fn text_of<'e>(expression: &'e Expression) -> Option<&'e str> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(text) => text.value.as_str(),
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        _ => None,
    }
}

pub fn argument<'b, 'a>(list: &'b [Argument<'a>], index: usize) -> Option<&'b Expression<'a>> {
    list.get(index).and_then(Argument::as_expression)
}

fn text_argument(call: &CallExpression) -> String {
    let given = argument(&call.arguments, 0).and_then(text_of);
    given.unwrap_or_default().to_string()
}

fn option<'a>(list: &'a [Argument<'a>], key: &str) -> Option<&'a Expression<'a>> {
    let Expression::ObjectExpression(object) = argument(list, 0)?.get_inner_expression() else {
        return None;
    };
    object.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => {
            (key_name(&property.key).as_deref() == Some(key)).then_some(&property.value)
        }
        ObjectPropertyKind::SpreadProperty(_) => None,
    })
}

fn embedded_driver(source: &str) -> bool {
    let driver = source.strip_prefix("drizzle-orm/").unwrap_or_default();
    matches!(
        driver,
        "better-sqlite3" | "bun-sqlite" | "expo-sqlite" | "op-sqlite" | "sql-js" | "durable-sqlite" | "node-sqlite"
    )
}

pub fn client_here(library: Library, module: usize, at: u32) -> Rc<Client> {
    Client::new(Some(library), format!("site:{module}:{at}"))
}

fn made_by_typeorm<'a>(thing: &Thing<'a>, method: &str, call: &CallExpression) -> Option<Thing<'a>> {
    let source = match thing {
        Thing::Client(client) if client.library == Some(Library::TypeOrm) => client.source.clone(),
        Thing::Manager(source) | Thing::Runner(source) => source.clone(),
        _ => return None,
    };
    Some(match method {
        "getRepository" => Thing::Repository(source, text_argument(call)),
        "createEntityManager" => Thing::Manager(source),
        _ => Thing::Runner(source),
    })
}

fn typeorm_global<'a>(name: &str, call: &CallExpression) -> Option<Thing<'a>> {
    match name {
        "getRepository" => Some(Thing::Repository(Source::Default, text_argument(call))),
        "getManager" => Some(Thing::Manager(Source::Default)),
        "getConnection" => Some(Thing::Client(Client::new(
            Some(Library::TypeOrm),
            "typeorm".to_string(),
        ))),
        _ => None,
    }
}

fn data_source<'a>(new: &NewExpression, module: usize) -> Thing<'a> {
    let mut client = (*client_here(Library::TypeOrm, module, new.span.start)).clone();
    client.source = Source::Site(client.id.clone());
    let kind = option(&new.arguments, "type").and_then(text_of);
    client.one_connection = matches!(kind, Some("sqlite" | "better-sqlite3" | "sqljs"));
    Thing::Client(Rc::new(client))
}

fn sequelize<'a>(source: &str, module: usize, at: u32) -> Thing<'a> {
    let mut client = (*client_here(Library::Sequelize, module, at)).clone();
    client.follows_transactions = source == "@sequelize/core";
    Thing::Client(Rc::new(client))
}

fn instance_of<'a>((source, name): (&str, &str), new: &NewExpression, module: usize) -> Option<Thing<'a>> {
    let at = new.span.start;
    match (source, name.rsplit('.').next().unwrap_or_default()) {
        (_, "PrismaClient") => Some(Thing::Client(client_here(Library::Prisma, module, at))),
        ("kysely", "Kysely") => Some(Thing::Client(client_here(Library::Kysely, module, at))),
        ("pg", "Client") => Some(Thing::Package(source.to_string(), "one connection".to_string())),
        ("typeorm", "DataSource") => Some(data_source(new, module)),
        ("sequelize" | "sequelize-typescript" | "@sequelize/core", "Sequelize" | "default") => {
            Some(sequelize(source, module, at))
        }
        _ => None,
    }
}

impl<'a> World<'_, 'a> {
    pub fn called(&mut self, at: At<'_, 'a>, call: &'a CallExpression<'a>) -> Thing<'a> {
        let callee = call.callee.get_inner_expression();
        if let Expression::Identifier(name) = callee
            && name.name == "require"
            && let Some(source) = argument(&call.arguments, 0).and_then(text_of)
        {
            return self.required(at, source, Some("default"));
        }
        if let Expression::StaticMemberExpression(member) = callee {
            let object = self.eval(at.deeper(), &member.object);
            let method = member.property.name.as_str();
            if let Some(found) = self.method_result(at, object, (method, call)) {
                return found;
            }
        }
        match self.eval(at.deeper(), &call.callee) {
            Thing::Package(source, name) => self.package_call(at, (&source, &name), call),
            _ => Thing::Unknown(format!("call:{}:{}", at.module, call.span.start)),
        }
    }

    fn method_result(
        &mut self,
        at: At<'_, 'a>,
        object: Thing<'a>,
        (method, call): (&str, &'a CallExpression<'a>),
    ) -> Option<Thing<'a>> {
        match method {
            "$extends" => self.client_of(&object).map(Thing::Client),
            "getRepository" | "createEntityManager" | "createQueryRunner" => made_by_typeorm(&object, method, call),
            "define" => self.defined(object, call),
            "prepare" => {
                let found = self.eval(at.deeper(), root_of(&call.callee));
                self.client_of(&found).map(Thing::Part)
            }
            name if ROWS.contains(&name) => self.row(object),
            _ => None,
        }
    }

    fn defined(&mut self, object: Thing<'a>, call: &CallExpression) -> Option<Thing<'a>> {
        let Thing::Client(client) = object else { return None };
        if client.library != Some(Library::Sequelize) {
            return None;
        }
        self.model_owners.insert(text_argument(call), client.id.clone());
        Some(Thing::Model(text_argument(call)))
    }

    fn row(&mut self, object: Thing<'a>) -> Option<Thing<'a>> {
        let object = match object {
            Thing::Class(at, class) => self.class_value(at, class)?,
            other => other,
        };
        match object {
            Thing::Model(model) => Some(Thing::Row(model)),
            _ => None,
        }
    }

    fn package_call(
        &mut self,
        at: At<'_, 'a>,
        (source, name): (&str, &str),
        call: &'a CallExpression<'a>,
    ) -> Thing<'a> {
        let start = call.span.start;
        let unknown = Thing::Unknown(format!("call:{}:{start}", at.module));
        let last = name.rsplit('.').next().unwrap_or(name);
        if source.starts_with("drizzle-orm") && last == "drizzle" {
            return self.drizzle(at, source, call);
        }
        match (source, last) {
            ("knex", _) => Thing::Client(client_here(Library::Knex, at.module, start)),
            ("mysql2" | "mysql2/promise" | "mysql", "createConnection") => {
                Thing::Package(source.to_string(), "one connection".to_string())
            }
            ("typeorm", method) => typeorm_global(method, call).unwrap_or(unknown),
            _ => unknown,
        }
    }

    fn drizzle(&mut self, at: At<'_, 'a>, source: &str, call: &'a CallExpression<'a>) -> Thing<'a> {
        let mut client = (*client_here(Library::Drizzle, at.module, call.span.start)).clone();
        let connection = option(&call.arguments, "client")
            .or_else(|| option(&call.arguments, "connection"))
            .or_else(|| argument(&call.arguments, 0));
        client.one_connection = embedded_driver(source)
            || connection.is_some_and(|given| {
                let found = self.eval(at.deeper(), given);
                matches!(&found, Thing::Package(_, made) if made == "one connection")
            });
        Thing::Client(Rc::new(client))
    }

    pub fn made(&mut self, at: At<'_, 'a>, new: &'a NewExpression<'a>) -> Thing<'a> {
        let unknown = Thing::Unknown(format!("new:{}:{}", at.module, new.span.start));
        match self.eval(at.deeper(), &new.callee) {
            Thing::Class(found, class) => Thing::Instance(found, class),
            Thing::Package(source, name) => instance_of((&source, &name), new, at.module).unwrap_or(unknown),
            _ => unknown,
        }
    }
}
