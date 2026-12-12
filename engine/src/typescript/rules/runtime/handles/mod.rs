//! Listeners and timers a long-lived scope registers without releasing them in its close function. Ported from
//! `handle-releases.mts`.
mod releases;
pub mod release_listeners_on_close;
