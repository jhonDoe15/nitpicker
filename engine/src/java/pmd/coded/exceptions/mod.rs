//! Ports of PMD rules written in Java about thrown and caught exceptions.
mod declared;
mod stack;

use super::Port;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "PreserveStackTraceRule" => stack::preserve_stack_trace,
        "SignatureDeclareThrowsExceptionRule" => declared::signature_declare_throws_exception,
        _ => return None,
    })
}
