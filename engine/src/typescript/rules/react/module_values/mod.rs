//! `module-values/`: what a module-level name stands for, read from the module that declares it.
mod facts;
mod lookup;
mod shapes;

pub use facts::{DEFAULT_EXPORT, Facts, ImportedName, Target, facts_of};
pub use lookup::{Resolved, callee_binding, local_value};
pub use shapes::{Callee, Shape};

use crate::typescript::rules::react::name_of;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::sync::Arc;

/// `moduleValueOf`: the value of an identifier that is a module-level or global name.
pub fn module_value_of(scopes: &Scopes, facts: &Arc<Facts>, identifier: Node) -> Option<Resolved> {
    let variable = variable_of(scopes, identifier)?;
    let top_level = scopes
        .scope_of(variable)
        .is_some_and(|(kind, _)| matches!(kind, ScopeKind::Module | ScopeKind::Global));
    if !top_level {
        return None;
    }
    local_value(facts, &name_of(Some(identifier))?)
}
