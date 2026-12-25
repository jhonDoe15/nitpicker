//! The `maxBuffer` of a call of `no-buffered-growing-output.mts`.
use super::number_text::locale_text;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::calls::option_lookup::{OptionLookup, option_value};
use crate::typescript::rules::support::view::Node;

/// What the options say about the size of the buffer.
pub enum Limit {
    /// Not known, so the call is left alone.
    Unknown,
    /// No limit.
    Unbounded,
    /// The default of the function.
    Default,
    /// A size, as text.
    Sized(String),
}

/// `limitOf`.
pub fn limit_of<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>) -> Limit {
    let OptionLookup::Known(value) = option_value(env, options, "maxBuffer") else {
        return Limit::Unknown;
    };
    let Some(value) = value else { return Limit::Default };
    match env.constant_number(env.resolve_constant(Some(value))) {
        None => Limit::Unknown,
        Some(size) if size <= 0.0 => Limit::Unknown,
        Some(size) if size.is_finite() => Limit::Sized(format!("{} bytes", locale_text(size))),
        Some(_) => Limit::Unbounded,
    }
}
