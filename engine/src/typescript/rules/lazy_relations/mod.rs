//! `no-lazy-relation-in-loop`: lazy TypeORM relations awaited once per loaded item.
mod fix;
pub mod no_lazy_relation_in_loop;
mod queries;
mod relations;
mod schema;
