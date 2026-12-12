//! What the child process rules share beyond the call forms: the bindings tracked while walking a file, the options
//! of a call, the values wrapped around a call and the awaiting of its result.
pub mod awaited;
pub mod option_lookup;
pub mod options_argument;
pub mod outer;
pub mod tracked;
