use super::super::Walk;
use crate::typescript::outside_transaction::chain::{Link, chain};
use crate::typescript::outside_transaction::things::{At, Library, Source, Thing};
use oxc_ast::ast::{CallExpression, Expression, TaggedTemplateExpression};
use oxc_span::GetSpan;

pub(super) struct Found<'a> {
    pub thing: Thing<'a>,
    pub links: Vec<Link<'a>>,
    pub from: usize,
    pub root: u32,
}

enum Step<'a> {
    Again(Thing<'a>),
    Next(Thing<'a>),
    Last(Thing<'a>),
    Stop,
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

fn take<'a>(found: &mut Found<'a>, step: Step<'a>) -> bool {
    match step {
        Step::Again(thing) => found.thing = thing,
        Step::Next(thing) => {
            found.thing = thing;
            found.from += 1;
        }
        Step::Last(thing) => {
            found.thing = thing;
            found.links[found.from].name = "";
            return false;
        }
        Step::Stop => return false,
    }
    true
}

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(super) fn is_outer_path(&self, thing: &Thing) -> bool {
        matches!(thing, Thing::Unknown(path) if *path == self.client.id)
    }

    pub(super) fn resolve(&mut self, expression: &'a Expression<'a>) -> Option<Found<'a>> {
        let (root, links) = chain(expression);
        if let Expression::TaggedTemplateExpression(tagged) = root {
            return self.executed(tagged, links);
        }
        let thing = self.world.eval(At::new(self.module, &self.env), root);
        let mut found = Found {
            thing,
            links,
            from: 0,
            root: root.span().start,
        };
        while self.advance(&mut found) {}
        Some(found)
    }

    fn executed(&mut self, tagged: &'a TaggedTemplateExpression<'a>, links: Vec<Link<'a>>) -> Option<Found<'a>> {
        let sql = matches!(&tagged.tag, Expression::Identifier(id) if id.name == "sql");
        let execute = links.first().filter(|link| sql && link.name == "execute")?;
        let given = execute.call?.arguments.first()?.as_expression()?;
        let thing = self.world.eval(At::new(self.module, &self.env), given);
        Some(Found {
            thing,
            links,
            from: 0,
            root: tagged.span.start,
        })
    }

    fn advance(&mut self, found: &mut Found<'a>) -> bool {
        let Some(link) = found.links.get(found.from) else {
            return false;
        };
        let (name, call) = (link.name, link.call);
        if let Thing::Class(module, class) = found.thing
            && let Some(value) = self.world.class_value(module, class)
        {
            found.thing = value;
            return true;
        }
        if self.is_outer_path(&found.thing) {
            return false;
        }
        let step = match call {
            Some(call) => self.through_call(&found.thing, name, call),
            None => self.through_member(&found.thing, name),
        };
        take(found, step)
    }

    fn through_call(&mut self, thing: &Thing<'a>, name: &str, call: &'a CallExpression<'a>) -> Step<'a> {
        if let Thing::Instance(module, class) = *thing
            && let Some(found) = self.world.inherited_repository(module, class, name)
        {
            return Step::Again(found);
        }
        let factory = matches!(name, "getRepository" | "createEntityManager" | "createQueryRunner");
        let unnamed = name.is_empty() && !database(thing);
        if !unnamed && !(factory && database(thing)) {
            return self.builder(thing, name);
        }
        let made = self.world.called(At::new(self.module, &self.env), call);
        match unnamed && !database(&made) {
            true => Step::Stop,
            false => Step::Next(made),
        }
    }

    fn builder(&mut self, thing: &Thing<'a>, name: &str) -> Step<'a> {
        let member = self.world.member(At::new(self.module, &self.env), thing.clone(), name);
        let builder = match &member {
            Thing::Client(client) => client.library == Some(Library::Knex),
            other => self.client.library == Some(Library::Knex) && self.is_outer_path(other),
        };
        match builder && !database(thing) {
            true => Step::Last(member),
            false => Step::Stop,
        }
    }

    fn through_member(&mut self, thing: &Thing<'a>, name: &str) -> Step<'a> {
        let through = match thing {
            Thing::Client(_) => matches!(name, "manager" | "models"),
            Thing::Repository(..) | Thing::Runner(_) => name == "manager",
            Thing::Registry(_) => true,
            other => !database(other),
        };
        if !through {
            return Step::Stop;
        }
        Step::Next(self.world.member(At::new(self.module, &self.env), thing.clone(), name))
    }

    pub(in super::super) fn belongs(&mut self, thing: &Thing<'a>) -> bool {
        match self.client.library {
            Some(Library::TypeOrm) => self.same_data_source(thing),
            Some(Library::Sequelize) => self.same_sequelize(thing),
            _ => {
                let outer = self.client.clone();
                self.world.client_of(thing).is_some_and(|client| client.id == outer.id)
            }
        }
    }

    fn same_data_source(&self, thing: &Thing) -> bool {
        let outer = &self.client;
        match thing {
            Thing::Repository(source, _) | Thing::Manager(source) | Thing::Runner(source) => *source == outer.source,
            Thing::Record(_) => !matches!(outer.source, Source::Named(_)),
            Thing::Client(client) | Thing::Part(client) => {
                client.library == outer.library && client.source == outer.source
            }
            other => self.is_outer_path(other),
        }
    }

    fn same_sequelize(&mut self, thing: &Thing<'a>) -> bool {
        let outer = self.client.clone();
        if let Thing::Model(name) | Thing::Row(name) = thing {
            let owner = self.world.model_owners.get(name);
            return owner.is_none_or(|owner| !outer.id.starts_with("site:") || *owner == outer.id);
        }
        self.world.client_of(thing).is_some_and(|client| {
            client.id == outer.id || (client.library == outer.library && outer.id.starts_with("type:"))
        })
    }
}
