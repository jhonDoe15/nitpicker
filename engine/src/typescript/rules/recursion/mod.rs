//! Rules about functions that call themselves.
pub mod no_self_recursion;
mod bounded;
mod file_calls;
pub mod operand_depth;
pub mod guards;
pub mod cyclic;
