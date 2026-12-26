//! `mayBeDescriptor` (`descriptor-argument.mts`): the first argument may be a file descriptor instead of a path.
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::security_values::unwrapped;
use crate::typescript::rules::support::nodes::{is_identifier, name_of};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::tables::type_flags;

fn import_of<'v>(scopes: &Scopes<'_, 'v>, name: Node<'v>) -> Option<Def<'v>> {
    let definition = scopes.defs(scopes.variable_named(name)?).into_iter().next()?;
    let source = definition
        .node
        .parent()
        .filter(|parent| definition.kind == DefKind::ImportBinding && parent.is("ImportDeclaration"))
        .and_then(|declaration| string_value(declaration.node("source")))?;
    matches!(source.as_str(), "path" | "node:path").then_some(definition)
}

fn is_builder(name: Option<String>) -> bool {
    matches!(name.as_deref(), Some("join" | "resolve"))
}

fn is_path_builder_call<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    if callee.is("Identifier") {
        return import_of(scopes, callee).is_some_and(|definition| {
            let imported = definition.node.node("imported");
            definition.node.is("ImportSpecifier")
                && imported.is_some_and(|imported| imported.is("Identifier"))
                && is_builder(name_of(imported))
        });
    }
    let object = callee
        .node("object")
        .filter(|object| callee.is("MemberExpression") && !callee.flag("computed") && object.is("Identifier"));
    object.is_some_and(|object| import_of(scopes, object).is_some() && is_builder(name_of(callee.node("property"))))
}

fn looks_like_path<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    match node.kind() {
        "Literal" => string_value(Some(node)).is_some(),
        "TemplateLiteral" => true,
        "NewExpression" => is_identifier(node.node("callee"), "URL"),
        "CallExpression" => is_path_builder_call(scopes, node),
        _ => false,
    }
}

/// `isPathType`; `None` where no types are known.
fn has_path_type(scopes: &Scopes, node: Node) -> Option<bool> {
    scopes.ask(|types| {
        let kind = types.type_at(node.start(), node.end())?;
        Some(types.union_parts(&kind).iter().all(|leaf| {
            leaf.flags & type_flags::STRING_LIKE != 0
                || (leaf.flags & type_flags::OBJECT != 0
                    && types
                        .symbol(leaf)
                        .is_some_and(|symbol| matches!(symbol.name.as_str(), "Buffer" | "URL")))
        }))
    })
}

pub fn may_be_descriptor<'v>(scopes: &Scopes<'_, 'v>, argument: Node<'v>) -> bool {
    let target = unwrapped(argument);
    !looks_like_path(scopes, target) && !has_path_type(scopes, target).unwrap_or(false)
}
