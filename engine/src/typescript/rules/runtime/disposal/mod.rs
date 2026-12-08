//! Async methods of disposable classes that act after an `await` without checking the disposed flag. Ported from
//! `disposal-flags.mts` and `after-await-uses.mts`.
mod flags;
pub mod no_use_after_await_when_disposed;
mod uses;
