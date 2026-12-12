//! The classes an effects run reads: `store` holds what all modules share, `index` and `path` are one module's
//! view of them, `lines` maps class-file lines to source lines.
pub mod annotations;
pub mod index;
pub mod lines;
pub mod path;
pub mod store;
