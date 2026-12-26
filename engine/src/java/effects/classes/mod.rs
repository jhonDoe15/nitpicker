//! The classes an effects run reads: `store` holds what all modules share, `index` and `path` are one module's
//! view of them, `loaded` is one class with its code.
pub mod annotations;
pub mod index;
mod loaded;
pub mod path;
pub mod store;
