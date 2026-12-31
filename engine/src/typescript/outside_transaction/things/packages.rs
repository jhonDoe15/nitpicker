use super::{Client, Env, Library, Source, Thing, World};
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

fn option<'a>(list: &'a [Argument<'a>], key: &str) -> Option<&'a Expression<'a>> {
    let Expression::ObjectExpression(object) = argument(list, 0)?.get_inner_expression() else {
        return None;
    };
    object.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => {
            (super::eval::key_name(&property.key) == Some(key)).then_some(&property.value)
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

impl<'a> World<'_, 'a> {
    pub fn called(&mut self, module: usize, call: &'a CallExpression<'a>, env: &Env<'a>, depth: usize) -> Thing<'a> {
        let unknown = Thing::Unknown(format!("call:{module}:{}", call.span.start));
        let callee = call.callee.get_inner_expression();
        if let Expression::Identifier(name) = callee
            && name.name == "require"
            && let Some(source) = argument(&call.arguments, 0).and_then(text_of)
        {
            return self.required(module, source, Some("default"), depth);
        }
        if let Expression::StaticMemberExpression(member) = callee {
            let object = self.eval(module, &member.object, env, depth + 1);
            let method = member.property.name.as_str();
            if let Some(found) = self.method_result(module, object, method, call, env, depth) {
                return found;
            }
        }
        match self.eval(module, &call.callee, env, depth + 1) {
            Thing::Package(source, name) => self.package_call(module, &source, &name, call, env, depth),
            _ => unknown,
        }
    }

    fn method_result(
        &mut self,
        module: usize,
        object: Thing<'a>,
        method: &str,
        call: &'a CallExpression<'a>,
        env: &Env<'a>,
        depth: usize,
    ) -> Option<Thing<'a>> {
        let entity = || {
            argument(&call.arguments, 0)
                .and_then(text_of)
                .unwrap_or_default()
                .to_string()
        };
        let source_of = |thing: &Thing<'a>| match thing {
            Thing::Client(client) if client.library == Some(Library::TypeOrm) => Some(client.source.clone()),
            Thing::Manager(source) | Thing::Runner(source) => Some(source.clone()),
            _ => None,
        };
        match method {
            "$extends" => self.client_of(&object).map(Thing::Client),
            "getRepository" => source_of(&object).map(|source| Thing::Repository(source, entity())),
            "createEntityManager" => source_of(&object).map(Thing::Manager),
            "createQueryRunner" => source_of(&object).map(Thing::Runner),
            "define" => match object {
                Thing::Client(client) if client.library == Some(Library::Sequelize) => {
                    self.model_owners.insert(entity(), client.id.clone());
                    Some(Thing::Model(entity()))
                }
                _ => None,
            },
            "prepare" => {
                let root = super::super::query::root_of(&call.callee);
                let found = self.eval(module, root, env, depth + 1);
                self.client_of(&found).map(Thing::Part)
            }
            name if ROWS.contains(&name) => {
                let object = match object {
                    Thing::Class(at, class) => self.class_value(at, class)?,
                    other => other,
                };
                match object {
                    Thing::Model(model) => Some(Thing::Row(model)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn package_call(
        &mut self,
        module: usize,
        source: &str,
        name: &str,
        call: &'a CallExpression<'a>,
        env: &Env<'a>,
        depth: usize,
    ) -> Thing<'a> {
        let at = call.span.start;
        let last = name.rsplit('.').next().unwrap_or(name);
        if source.starts_with("drizzle-orm") && last == "drizzle" {
            let mut client = (*client_here(Library::Drizzle, module, at)).clone();
            let connection = option(&call.arguments, "client").or_else(|| option(&call.arguments, "connection"));
            client.one_connection = embedded_driver(source)
                || connection
                    .or_else(|| argument(&call.arguments, 0))
                    .is_some_and(|given| {
                        let found = self.eval(module, given, env, depth + 1);
                        matches!(&found, Thing::Package(_, made) if made == "one connection")
                    });
            return Thing::Client(Rc::new(client));
        }
        match (source, last) {
            ("knex", _) => Thing::Client(client_here(Library::Knex, module, at)),
            ("mysql2" | "mysql2/promise" | "mysql", "createConnection") => {
                Thing::Package(source.to_string(), "one connection".to_string())
            }
            ("typeorm", "getRepository") => {
                let entity = argument(&call.arguments, 0).and_then(text_of).unwrap_or_default();
                Thing::Repository(Source::Default, entity.to_string())
            }
            ("typeorm", "getManager") => Thing::Manager(Source::Default),
            ("typeorm", "getConnection") => Thing::Client(Client::new(Some(Library::TypeOrm), "typeorm".to_string())),
            _ => Thing::Unknown(format!("call:{module}:{at}")),
        }
    }

    pub fn made(&mut self, module: usize, new: &'a NewExpression<'a>, env: &Env<'a>, depth: usize) -> Thing<'a> {
        let at = new.span.start;
        let unknown = Thing::Unknown(format!("new:{module}:{at}"));
        match self.eval(module, &new.callee, env, depth + 1) {
            Thing::Class(found, class) => Thing::Instance(found, class),
            Thing::Package(source, name) => match (source.as_str(), name.rsplit('.').next().unwrap_or_default()) {
                (_, "PrismaClient") => Thing::Client(client_here(Library::Prisma, module, at)),
                ("kysely", "Kysely") => Thing::Client(client_here(Library::Kysely, module, at)),
                ("pg", "Client") => Thing::Package(source, "one connection".to_string()),
                ("typeorm", "DataSource") => {
                    let mut client = (*client_here(Library::TypeOrm, module, at)).clone();
                    client.source = Source::Site(client.id.clone());
                    let kind = option(&new.arguments, "type").and_then(text_of);
                    client.one_connection = matches!(kind, Some("sqlite" | "better-sqlite3" | "sqljs"));
                    Thing::Client(Rc::new(client))
                }
                ("sequelize" | "sequelize-typescript" | "@sequelize/core", "Sequelize" | "default") => {
                    let mut client = (*client_here(Library::Sequelize, module, at)).clone();
                    client.follows_transactions = source == "@sequelize/core";
                    Thing::Client(Rc::new(client))
                }
                _ => unknown,
            },
            _ => unknown,
        }
    }
}
