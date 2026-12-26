//! `web/`: the request rules of ArchRules, run when Spring is on the class path. `spring-typed-request-field`
//! (`bodies.rs`, on the generic type model of `types.rs` and `untyped.rs`) and `spring-unmapped-exception`
//! (`unmapped.rs`, on the code ArchUnit records, `code.rs` over the class-file reader of `bytecode/`).
mod bodies;
mod bytecode;
mod code;
pub(super) mod outbound;
pub(super) mod types;
mod unmapped;
mod untyped;

pub(super) use bodies::{declared_methods, parameter_annotations};
pub(super) use code::{Code, class_files};

use super::layers::Roles;
use super::{Classes, Found};

pub fn check(classes: &Classes, roles: &Roles, sink: &mut Vec<Found>) {
    bodies::check(classes, roles, sink);
    unmapped::check(classes, roles, sink);
}
