//! Ports of PMD's code style rules about imports and qualified names, on a model of PMD's scope chains.
mod chain;
mod javadoc;
mod packages;
mod qualified;
mod unnecessary;

use super::Port;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "UnnecessaryImportRule" => unnecessary::unnecessary_import,
        "UnnecessaryFullyQualifiedNameRule" => qualified::unnecessary_fully_qualified_name,
        "LoosePackageCouplingRule" => packages::loose_package_coupling,
        _ => return None,
    })
}
