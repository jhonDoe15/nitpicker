//! Reading one module: which of its code runs in the browser, and what that code reads from the environment.
mod effects;
pub mod guards;
pub mod live;
pub mod load;
mod lookups;
pub mod module;
pub mod reads;
