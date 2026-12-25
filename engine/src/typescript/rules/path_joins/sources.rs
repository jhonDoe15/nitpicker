//! `listed-entry-sources.mts`: calls of an imported `fs` or `path` module, listing options that keep entry names
//! as written, and iteration callbacks that only read their parameters.
use super::references::{has_unsafe_object_references, references_of};
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};

pub const FS_MODULES: &[&str] = &["fs", "node:fs", "fs/promises", "node:fs/promises"];
pub const PATH_MODULES: &[&str] = &["path", "node:path", "path/posix", "node:path/posix"];

fn is_utf8(node: Node) -> bool {
    node.is("Literal")
        && matches!(node.get("value"), Value::Text(..))
        && matches!(node.text("value").as_deref(), Some("utf8" | "utf-8"))
}

fn imported_definition(scopes: &Scopes, definition: &Def, modules: &[&str]) -> bool {
    if definition.kind == DefKind::ImportBinding {
        let declaration = definition.node.parent().filter(|parent| parent.is("ImportDeclaration"));
        return declaration
            .and_then(|declaration| declaration.node("source"))
            .and_then(|source| source.text("value"))
            .is_some_and(|source| modules.contains(&source.as_ref()));
    }
    if definition.kind != DefKind::Variable {
        return false;
    }
    let Some(init) = definition.node.node("init").filter(|init| init.is("CallExpression")) else {
        return false;
    };
    let Some(callee) = init
        .node("callee")
        .filter(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("require"))
    else {
        return false;
    };
    let argument = init.list("arguments").first().copied().flatten();
    defs(scopes, callee).is_empty()
        && argument.is_some_and(|argument| {
            argument.is("Literal")
                && matches!(argument.get("value"), Value::Text(..))
                && argument
                    .text("value")
                    .is_some_and(|value| modules.contains(&value.as_ref()))
        })
}

fn stable_import_reference(node: Node, write: bool, init: bool) -> bool {
    if write {
        return init;
    }
    let Some(member) = node
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(node))
    else {
        return false;
    };
    let Some(owner) = member.parent() else { return true };
    !(owner.is("AssignmentExpression") && owner.node("left") == Some(member))
        && !owner.is("UpdateExpression")
        && !owner.is("UnaryExpression")
}

/// `isModuleCall`: `name(...)` or `name.method(...)` where `name` is an import or `require()` of the modules that
/// nothing reassigns.
pub fn is_module_call(scopes: &Scopes, call: Node, modules: &[&str]) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    let identifier = if callee.is("MemberExpression") {
        callee.node("object")
    } else {
        Some(callee)
    };
    let Some(identifier) = identifier.filter(|identifier| identifier.is("Identifier")) else {
        return false;
    };
    let Some(variable) = variable_of(scopes, identifier) else {
        return false;
    };
    let definitions = scopes.defs(variable);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    let plain = callee.is("Identifier");
    references_of(scopes, variable).into_iter().all(|(reference, init)| {
        if plain {
            !reference.write || init
        } else {
            stable_import_reference(reference.identifier, reference.write, init)
        }
    }) && imported_definition(scopes, definition, modules)
}

fn is_encoding_key(key: Node) -> bool {
    if key.is("Identifier") {
        return key.name().as_deref() == Some("encoding");
    }
    key.is("Literal") && matches!(key.get("value"), Value::Text(..)) && key.text("value").as_deref() == Some("encoding")
}

/// `usesOrdinaryEncoding`: no options, or `utf8` given as a string or as the only kind of `encoding` option.
pub fn uses_ordinary_encoding(call: Node) -> bool {
    let Some(option) = call.list("arguments").get(1).copied().flatten() else {
        return true;
    };
    if option.is("Literal") {
        return is_utf8(option);
    }
    if !option.is("ObjectExpression") {
        return false;
    }
    option.nodes("properties").into_iter().all(|property| {
        property.is("Property")
            && !property.flag("computed")
            && property.text("kind").as_deref() == Some("init")
            && !property.flag("method")
            && (!property.node("key").is_some_and(is_encoding_key) || property.node("value").is_some_and(is_utf8))
    })
}

/// `safeIterationCallback`: a function of at most two plain parameters that are only read.
pub fn safe_iteration_callback(scopes: &Scopes, callback: Node) -> bool {
    if !callback.is("ArrowFunctionExpression") && !callback.is("FunctionExpression") {
        return false;
    }
    let params = callback.list("params");
    params.len() <= 2
        && params.into_iter().all(|param| {
            let Some(param) = param.filter(|param| param.is("Identifier")) else {
                return false;
            };
            variable_of(scopes, param).is_some_and(|variable| !has_unsafe_object_references(scopes, variable))
        })
}
