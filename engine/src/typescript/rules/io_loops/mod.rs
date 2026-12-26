//! `no-io-in-loop`: a database query or a remote request once per loop item.
mod advice;
pub mod batch;
mod entity_factories;
mod exemptions;
pub mod no_io_in_loop;
pub mod parts;
mod passed_functions;
