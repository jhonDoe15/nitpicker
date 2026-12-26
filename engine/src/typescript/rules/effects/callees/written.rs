//! `callEffects`: what a call of the checked file does, from the compiler's types where they are known, and from
//! its names and the module its receiver is imported from where they are not.
use super::calls::callee_origin;
use crate::typescript::rules::effects::flow::is_terminal_method;
use crate::typescript::rules::effects::packages::{is_known_package, library_kind};
use crate::typescript::rules::effects::summaries::State;
use crate::typescript::rules::effects::tags::{Effects, direct_effects, named_kind};
use crate::typescript::rules::held_scopes::estree_calls::resolved_call_view;
use crate::typescript::rules::held_scopes::owners::compiler_call;
use crate::typescript::rules::jobs::item_work::is_consumed;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::writes::imports::{ImportedBinding, imported_bindings};
use std::collections::HashMap;
use std::rc::Rc;

struct Imports(HashMap<String, ImportedBinding>);

/// `untypedEffects`.
fn named_effects(scopes: &Scopes, call: Node) -> Effects {
    let Some(view) = resolved_call_view(scopes, call) else {
        return Vec::new();
    };
    let imports = call.view.memo(|view| Imports(imported_bindings(view.program())));
    let root = view.root.and_then(|root| root.name());
    let package = root
        .and_then(|root| imports.0.get(root.as_ref()))
        .map(|binding| binding.module.as_str());
    let kind = match package.filter(|package| is_known_package(package)) {
        Some(package) => library_kind(package, &view, &mut |_| {
            is_terminal_method(view.method.as_deref()) || is_consumed(call)
        }),
        None => named_kind(&view),
    };
    direct_effects(kind, package, &view)
}

/// `None` when the compiler refused.
pub fn effects_of(types: &mut Types, state: &mut State, scopes: &Scopes, call: Node) -> Option<Rc<Effects>> {
    if !types.asks_types() {
        return Some(Rc::new(named_effects(scopes, call)));
    }
    let compiler = compiler_call(types, call)?;
    Some(state.call_effects(types, &compiler))
}

/// The package the callee is declared in: `Some(None)` where it has none or no types are known, `None` when the
/// compiler refused.
pub fn callee_package(types: &mut Types, call: Node) -> Option<Option<String>> {
    if !types.asks_types() {
        return Some(None);
    }
    let compiler = compiler_call(types, call)?;
    Some(callee_origin(types, &compiler).and_then(|origin| origin.package))
}
