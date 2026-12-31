//! Type questions answered by the TypeScript compiler's own API server (`tsc --api`, TypeScript 7 and later).
//! The engine keeps its own tree and rule logic; only the questions a rule has about types go over the pipe.
pub mod ahead;
pub mod channel;
pub mod compiler;
pub mod direct;
pub mod forgotten;
pub mod held;
mod kept_types;
mod linked;
mod loads;
pub mod nodes;
pub mod protocol;
pub mod server;
pub mod session;
mod silence;
pub mod tables;
pub mod text;
