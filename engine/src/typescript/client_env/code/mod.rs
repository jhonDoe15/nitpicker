//! Reading one module: which of its code runs in the browser, and what that code reads from the environment.
pub mod fallbacks;
mod guards;
pub mod live;
mod lookups;
pub mod module;
pub mod reads;
