//! Rules about the boundary where outside data comes in: it is parsed by a schema, not checked by hand.
pub mod handwritten_guard;
mod instanceof_guards;
mod schema_calls;
mod schema_receivers;
mod schema_fields;
pub mod unvalidated_schema_field;
