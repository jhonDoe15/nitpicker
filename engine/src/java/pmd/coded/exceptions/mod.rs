//! Ports of PMD rules written in Java about thrown and caught exceptions.
mod declared;
mod stack;
mod thrown;

use super::Port;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "PreserveStackTraceRule" => stack::preserve_stack_trace,
        "SignatureDeclareThrowsExceptionRule" => declared::signature_declare_throws_exception,
        "ExceptionAsFlowControlRule" => thrown::exception_as_flow_control,
        "AvoidThrowingNullPointerExceptionRule" => thrown::avoid_throwing_null_pointer_exception,
        _ => return None,
    })
}
