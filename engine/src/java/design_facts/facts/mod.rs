//! `facts/`: what is prepared on the model and written out of it.
mod callables;
mod mutability;
mod prepare;
mod surface;
mod types;

pub(super) use mutability::CREATED;
pub(super) use prepare::{annotation_name, prepare};
pub(super) use surface::is_main;
