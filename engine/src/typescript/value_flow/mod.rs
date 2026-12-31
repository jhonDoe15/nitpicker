mod combine;
mod machine;
mod module;
mod modules;
mod shape;
mod value;

pub use machine::{Call, Machine, Rules, Write, segments};
pub use machine::{decorator_name, function_of, parameter_name, route_path};
pub use module::{Export, Module, Top};
pub use modules::{Exported, Project};
pub use shape::{Check, Field, Function, Object, Schema, Shape, Value};
pub use value::{Origin, Place, key_name};

use oxc_allocator::Allocator;

pub fn with_project<R>(run: impl for<'a> FnOnce(&mut Project<'a>) -> R) -> R {
    let allocator = Allocator::default();
    run(&mut Project::new(&allocator))
}
