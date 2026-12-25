//! `stores/store-hooks.mts`: which store hook a called name is.
use crate::typescript::rules::react::module_values::{
    Callee, DEFAULT_EXPORT, Facts, ImportedName, Resolved, Shape, callee_binding, module_value_of,
};
use crate::typescript::rules::react::name_of;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::nodes::is_hook_name;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::sync::Arc;

/// `StoreHook`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StoreHook {
    Redux,
    Zustand,
    ZustandStore,
}

const ZUSTAND_SOURCES: [&str; 2] = ["zustand", "zustand/react"];

fn package_hook(binding: &ImportedName) -> Option<StoreHook> {
    if binding.source == "react-redux" && binding.name == "useSelector" {
        return Some(StoreHook::Redux);
    }
    (ZUSTAND_SOURCES.contains(&binding.source.as_str()) && binding.name == "useStore")
        .then_some(StoreHook::ZustandStore)
}

fn is_typed_redux_hook(facts: &Arc<Facts>, callee: &Callee, argument_count: usize) -> bool {
    let Callee::Member { owner, name } = callee else {
        return false;
    };
    if name != "withTypes" || argument_count != 0 {
        return false;
    }
    callee_binding(facts, &Callee::Name(owner.clone())).and_then(|binding| package_hook(&binding))
        == Some(StoreHook::Redux)
}

fn is_zustand_factory(facts: &Arc<Facts>, callee: &Callee) -> bool {
    let Callee::Name(_) = callee else { return false };
    callee_binding(facts, callee).is_some_and(|binding| {
        ZUSTAND_SOURCES.contains(&binding.source.as_str())
            && (binding.name == "create" || binding.name == DEFAULT_EXPORT)
    })
}

fn is_zustand_hook(facts: &Arc<Facts>, callee: &Callee, argument_count: usize) -> bool {
    if argument_count == 0 {
        return false;
    }
    match callee {
        Callee::Call { callee, argument_count } => *argument_count == 0 && is_zustand_factory(facts, callee),
        other => is_zustand_factory(facts, other),
    }
}

fn hook_of_value(resolved: Option<Resolved>) -> Option<StoreHook> {
    match resolved? {
        Resolved::Package(binding) => package_hook(&binding),
        Resolved::Value {
            facts,
            shape: Shape::Call { callee, argument_count },
        } => {
            if is_typed_redux_hook(&facts, &callee, argument_count) {
                Some(StoreHook::Redux)
            } else {
                is_zustand_hook(&facts, &callee, argument_count).then_some(StoreHook::Zustand)
            }
        }
        Resolved::Value { .. } => None,
    }
}

fn imported_hook(definition: &Def) -> Option<StoreHook> {
    let declaration = definition
        .node
        .parent()
        .filter(|parent| parent.is("ImportDeclaration"))?;
    if !definition.node.is("ImportSpecifier") {
        return None;
    }
    let name = name_of(definition.node.node("imported"))?;
    let source = crate::typescript::rules::react::string_of(declaration.node("source")?)?;
    package_hook(&ImportedName { source, name })
}

/// `storeHookOf`: the store hook a called identifier is, through an import or a module-level constant.
pub fn store_hook_of(scopes: &Scopes, facts: impl FnOnce() -> Arc<Facts>, callee: Node) -> Option<StoreHook> {
    if !is_hook_name(callee.name()?.as_ref()) {
        return None;
    }
    let definition = defs(scopes, callee).into_iter().next();
    let direct = definition
        .filter(|definition| definition.kind == DefKind::ImportBinding)
        .and_then(|definition| imported_hook(&definition));
    direct.or_else(|| hook_of_value(module_value_of(scopes, &facts(), callee)))
}
