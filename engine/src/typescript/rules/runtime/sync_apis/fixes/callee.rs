//! `moduleCallee` (`module-callee.mts`): a called function a module exports, read from the module or imported by name.
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::support::nodes::{is_identifier, name_of};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

pub struct ModuleCallee {
    pub module: String,
    pub method: String,
    /// The name of the module's value the function is read from, none when the function itself is imported.
    pub object: Option<String>,
}

fn is_type_only(node: Node) -> bool {
    node.text("importKind").as_deref() == Some("type")
}

fn value_import(declaration: Node) -> Option<String> {
    (declaration.is("ImportDeclaration") && !is_type_only(declaration))
        .then(|| string_value(declaration.node("source")))
        .flatten()
}

fn required_module(init: Node) -> Option<String> {
    let arguments = init.list("arguments");
    let required = init.is("CallExpression") && is_identifier(init.node("callee"), "require") && arguments.len() == 1;
    required.then(|| string_value(arguments[0])).flatten()
}

fn namespace_module(definition: &Def) -> Option<String> {
    let node = definition.node;
    match node.kind() {
        "VariableDeclarator" => {
            let named = node.node("id").is_some_and(|id| id.is("Identifier"));
            node.node("init").filter(|_| named).and_then(required_module)
        }
        "TSImportEqualsDeclaration" if !is_type_only(node) => {
            let reference = node
                .node("moduleReference")
                .filter(|reference| reference.is("TSExternalModuleReference"))?;
            string_value(reference.node("expression"))
        }
        "ImportDefaultSpecifier" | "ImportNamespaceSpecifier" => value_import(node.parent()?),
        _ => None,
    }
}

fn member_callee<'v>(scopes: &Scopes<'_, 'v>, callee: Node<'v>) -> Option<ModuleCallee> {
    if callee.flag("computed") || callee.flag("optional") {
        return None;
    }
    let object = callee.node("object").filter(|object| object.is("Identifier"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    let symbol = scopes.variable_named(object)?;
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let reassigned = scopes
        .references(symbol)
        .iter()
        .any(|reference| reference.write && reference.identifier != definition.name);
    if reassigned {
        return None;
    }
    Some(ModuleCallee {
        module: namespace_module(definition)?,
        method: name_of(Some(property))?,
        object: name_of(Some(object)),
    })
}

fn named_callee<'v>(scopes: &Scopes<'_, 'v>, callee: Node<'v>) -> Option<ModuleCallee> {
    let definition = scopes.defs(scopes.variable_named(callee)?).into_iter().next()?;
    let specifier = definition.node;
    if definition.kind != DefKind::ImportBinding || !specifier.is("ImportSpecifier") || is_type_only(specifier) {
        return None;
    }
    let imported = specifier.node("imported")?;
    let method = if imported.is("Identifier") {
        name_of(Some(imported))
    } else {
        string_value(Some(imported))
    };
    Some(ModuleCallee {
        module: value_import(specifier.parent()?)?,
        method: method?,
        object: None,
    })
}

pub fn module_callee<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Option<ModuleCallee> {
    let callee = call.node("callee")?;
    match callee.kind() {
        "Identifier" => named_callee(scopes, callee),
        "MemberExpression" => member_callee(scopes, callee),
        _ => None,
    }
}
