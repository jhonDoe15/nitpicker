//! Rules about functions that call themselves.
mod bounded;
pub mod cyclic;
mod file_calls;
pub mod guards;
pub mod no_self_recursion;
pub mod operand_depth;
