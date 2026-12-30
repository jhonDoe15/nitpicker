//! The rules on who calls what, and in which order.
pub mod contracts;
pub mod forwarding;
pub mod pass_through;
pub mod protocols;

use super::facts::{Call, Callable, Type};
use super::index::Index;

/// A call of a member on a value of the caller.
#[derive(Clone, Copy)]
struct Received<'f> {
    receiver: &'f str,
    owner: &'f Type,
    member: &'f Callable,
    call: &'f Call,
}

/// The calls of members of project types in a callable, with their place among its calls.
fn received<'f>(callable: &'f Callable, index: &Index<'f>) -> Vec<(usize, Received<'f>)> {
    let found = |call: &'f Call| {
        let member = index.find_callable(&call.target)?;
        Some(Received {
            receiver: call.receiver.as_deref()?,
            owner: index.owner(member)?,
            member,
            call,
        })
    };
    (callable.calls.iter().enumerate())
        .filter_map(|(at, call)| Some((at, found(call)?)))
        .collect()
}
