mod chain;
mod libraries;
mod lists;
pub mod options;
pub mod tables;

pub use chain::{Link, chain, root_of};
pub use options::{Carried, carried, position};
pub use tables::survives_rollback;

use super::things::{Library, Thing};
use libraries::{drizzle, knex, kysely, prisma, sequelize, typeorm};

#[derive(Debug)]
pub struct Query {
    pub writes: bool,
    pub table: String,
    pub link: usize,
}

pub fn classify(library: Library, text: &str, thing: &Thing, links: &[Link]) -> Option<Query> {
    if matches!(thing, Thing::Part(_)) && links.first().is_some_and(|link| link.name == "prepare") {
        return None;
    }
    match library {
        Library::Prisma => prisma(text, links),
        Library::Drizzle => drizzle(text, links),
        Library::TypeOrm => typeorm(text, thing, links),
        Library::Sequelize => sequelize(text, thing, links),
        Library::Knex => knex(text, links),
        Library::Kysely => kysely(links),
        Library::Mikro => None,
    }
}
