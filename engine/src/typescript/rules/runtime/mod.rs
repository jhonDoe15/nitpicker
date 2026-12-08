//! Rules about child processes, promises, timers, listeners, streams, fan-out and resource release. They all read
//! the ESTree-shaped view.
mod release;
mod walk;

use super::Rule;

pub const RULES: &[(&str, Rule)] = &[("no-release-outside-finally", release::outside_finally::check)];
