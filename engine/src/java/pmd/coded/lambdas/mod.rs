//! Ports of PMD rules about lambdas, with PMD's expression printer that their messages use.
mod method_refs;
pub(super) mod printer;

use super::Port;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "LambdaCanBeMethodReferenceRule" => method_refs::lambda_can_be_method_reference,
        _ => return None,
    })
}
