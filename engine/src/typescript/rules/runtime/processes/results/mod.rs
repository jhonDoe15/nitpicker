//! Child process results: judged by the exit status alone, or by the text on standard error.
pub mod no_status_only_spawn_check;
pub mod no_stderr_as_failure;
mod result_fields;
mod stderr_sources;
