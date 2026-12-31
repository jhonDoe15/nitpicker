use super::super::Walk;
use crate::typescript::outside_transaction::query::{self, Link};
use crate::typescript::outside_transaction::things::{Library, Source, Thing};
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

pub(super) struct Found<'a> {
    pub thing: Thing<'a>,
    pub links: Vec<Link<'a>>,
    pub from: usize,
    pub root: u32,
}

pub(super) fn database(thing: &Thing) -> bool {
    matches!(
        thing,
        Thing::Client(_)
            | Thing::Part(_)
            | Thing::Repository(..)
            | Thing::Manager(_)
            | Thing::Runner(_)
            | Thing::Record(_)
            | Thing::Model(_)
            | Thing::Row(_)
    )
}

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(super) fn is_outer_path(&self, thing: &Thing) -> bool {
        matches!(thing, Thing::Unknown(path) if *path == self.client.id)
    }

    pub(super) fn resolve(&mut self, expression: &'a Expression<'a>) -> Option<Found<'a>> {
        let (root, mut links) = query::chain(expression);
        let start = root.span().start;
        if let Expression::TaggedTemplateExpression(tagged) = root {
            let sql = matches!(&tagged.tag, Expression::Identifier(id) if id.name == "sql");
            let execute = links.first().filter(|link| sql && link.name == "execute")?;
            let given = execute.call?.arguments.first()?.as_expression()?;
            let thing = self.world.eval(self.module, given, &self.env, 0);
            return Some(Found {
                thing,
                links,
                from: 0,
                root: start,
            });
        }
        let mut thing = self.world.eval(self.module, root, &self.env, 0);
        let mut from = 0;
        while let Some(link) = links.get(from) {
            if let Thing::Class(module, class) = thing
                && let Some(found) = self.world.class_value(module, class)
            {
                thing = found;
                continue;
            }
            if self.is_outer_path(&thing) {
                break;
            }
            let name = link.name;
            if let Some(call) = link.call {
                if let Thing::Instance(module, class) = thing
                    && let Some(found) = self.world.inherited_repository(module, class, name)
                {
                    thing = found;
                    continue;
                }
                let factory = matches!(name, "getRepository" | "createEntityManager" | "createQueryRunner");
                if name.is_empty() && !database(&thing) {
                    let made = self.world.called(self.module, call, &self.env, 0);
                    if !database(&made) {
                        break;
                    }
                    thing = made;
                } else if factory && database(&thing) {
                    thing = self.world.called(self.module, call, &self.env, 0);
                } else {
                    let member = self.world.member(thing.clone(), name, &self.env, 0);
                    let builder = match &member {
                        Thing::Client(client) => client.library == Some(Library::Knex),
                        other => self.client.library == Some(Library::Knex) && self.is_outer_path(other),
                    };
                    if builder && !database(&thing) {
                        thing = member;
                        links[from].name = "";
                    }
                    break;
                }
            } else {
                let through = match &thing {
                    Thing::Client(_) => matches!(link.name, "manager" | "models"),
                    Thing::Repository(..) | Thing::Runner(_) => link.name == "manager",
                    Thing::Registry(_) => true,
                    other => !database(other),
                };
                if !through {
                    break;
                }
                thing = self.world.member(thing, link.name, &self.env, 0);
            }
            from += 1;
        }
        Some(Found {
            thing,
            links,
            from,
            root: start,
        })
    }

    pub(in super::super) fn belongs(&mut self, thing: &Thing<'a>) -> bool {
        let outer = self.client.clone();
        match outer.library {
            Some(Library::TypeOrm) => match thing {
                Thing::Repository(source, _) | Thing::Manager(source) | Thing::Runner(source) => {
                    *source == outer.source
                }
                Thing::Record(_) => !matches!(outer.source, Source::Named(_)),
                Thing::Client(client) | Thing::Part(client) => {
                    client.library == outer.library && client.source == outer.source
                }
                other => self.is_outer_path(other),
            },
            Some(Library::Sequelize) => match thing {
                Thing::Model(name) | Thing::Row(name) => {
                    let owner = self.world.model_owners.get(name);
                    owner.is_none_or(|owner| !outer.id.starts_with("site:") || *owner == outer.id)
                }
                other => self.world.client_of(other).is_some_and(|client| {
                    client.id == outer.id || (client.library == outer.library && outer.id.starts_with("type:"))
                }),
            },
            _ => self.world.client_of(thing).is_some_and(|client| client.id == outer.id),
        }
    }
}
