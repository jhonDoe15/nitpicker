//! `resolveVitestFn` and `resolveScope`: where the first name of a call comes from, as the plugin finds it in ESLint's scopes.
use super::super::super::support::scope::{Def, DefKind, Scopes};
use super::super::super::support::view::Node;
use super::super::super::testing_library::nodes::{
    accessor, identifier, identifier_name, is_named, string_literal, string_node,
};
use super::{Dialect, Runner, TEST_CASE_NAMES};

pub enum Resolved {
    /// A variable of the file that is not an import of the test API.
    Local,
    /// A name a test callback takes from its context.
    TestContext,
    Import {
        source: String,
        imported: String,
        local: String,
    },
}

#[derive(Clone, Copy, PartialEq)]
pub enum HeadKind {
    Import,
    Global,
    TestContext,
}

pub struct Head {
    pub kind: HeadKind,
    pub original: Option<String>,
    pub local: String,
}

fn is_function(node: Node) -> bool {
    node.is("FunctionExpression") || node.is("ArrowFunctionExpression")
}

/// The name the preset's `node-test` plugin gives a default import or a whole `require` of `node:test`.
const DEFAULT_EXPORT: &str = "test";

/// `describeImportDefAsImport` and `describeVariableDefAsImport`, through the `node-test` plugin's view of a default
/// import or a whole `require` of the package as its `test` export when the runner has one.
fn import_details(definition: &Def, runner: Runner) -> Option<(String, String, String)> {
    match definition.kind {
        DefKind::ImportBinding => {
            let declaration = definition.node.parent()?;
            let source = declaration
                .node("source")
                .and_then(|source| source.text("value"))
                .map(|value| value.into_owned())
                .unwrap_or_default();
            let default_test =
                runner.default_is_test && definition.node.is("ImportDefaultSpecifier") && source == runner.package;
            if declaration.is("TSImportEqualsDeclaration") || (!definition.node.is("ImportSpecifier") && !default_test)
            {
                return None;
            }
            let imported = if default_test {
                DEFAULT_EXPORT.to_string()
            } else {
                identifier_name(definition.node.node("imported"))?
            };
            if declaration.text("importKind").as_deref() == Some("type") {
                return None;
            }
            Some((source, imported, identifier_name(definition.node.node("local"))?))
        }
        DefKind::Variable => {
            let init = definition.node.node("init")?;
            let whole_require = runner.default_is_test
                && identifier(definition.node.node("id")).is_some()
                && init.is("CallExpression")
                && is_named(init.node("callee"), "require")
                && string_literal(init.nodes("arguments").first().copied()).as_deref() == Some(runner.package);
            if whole_require {
                return Some((
                    runner.package.to_string(),
                    DEFAULT_EXPORT.to_string(),
                    definition.name.name()?.into_owned(),
                ));
            }
            let source = match init.kind() {
                "AwaitExpression" => init
                    .node("argument")
                    .filter(|argument| argument.is("ImportExpression"))
                    .and_then(|import| import.node("source")),
                "CallExpression" if is_named(init.node("callee"), "require") => {
                    init.nodes("arguments").first().copied()
                }
                _ => None,
            };
            let source = string_node(source)?;
            let property = definition.name.parent().filter(|parent| parent.is("Property"))?;
            Some((
                source,
                accessor(property.node("key"))?,
                definition.name.name()?.into_owned(),
            ))
        }
        _ => None,
    }
}

/// The first name of the extended test, as `getNodeName(init.callee.object)?.split(".")[0]`.
fn extended_root(definition: &Def) -> Option<String> {
    if !definition.node.is("VariableDeclarator") || identifier(definition.node.node("id")).is_none() {
        return None;
    }
    let callee = definition
        .node
        .node("init")
        .filter(|init| init.is("CallExpression"))?
        .node("callee")
        .filter(|callee| callee.is("MemberExpression"))?;
    if !is_named(callee.node("property"), "extend") {
        return None;
    }
    let name = super::node_name(callee.node("object")?)?;
    name.split('.').next().map(str::to_string)
}

fn first_property_names(definition: &Def, name: &str) -> bool {
    let Some(pattern) = definition
        .node
        .nodes("params")
        .into_iter()
        .find(|param| param.is("ObjectPattern"))
    else {
        return false;
    };
    let property = pattern
        .nodes("properties")
        .into_iter()
        .find(|property| property.is("Property"));
    property
        .and_then(|property| property.node("key"))
        .filter(|key| key.is("Identifier"))
        .and_then(|key| key.name())
        .is_some_and(|key| key == name)
}

fn named_parameter_of_test(definition: &Def) -> bool {
    let Some(parameter) = definition
        .node
        .nodes("params")
        .into_iter()
        .find(|param| param.is("Identifier"))
    else {
        return false;
    };
    let call = parameter
        .parent()
        .and_then(|function| function.parent())
        .filter(|call| call.is("CallExpression"));
    call.and_then(|call| identifier_name(call.node("callee")))
        .is_some_and(|callee| TEST_CASE_NAMES.contains(&callee.as_str()))
}

/// `resolveScope(getScope(at), name)`: `None` when no scope declares the name. Jest's `resolveScope` skips a name with no
/// definition (a configured global) and goes on up to the global scope; vitest's has the test context and `.extend`.
pub fn resolve_scope(scopes: &Scopes, at: Node, name: &str, runner: Runner) -> Option<Resolved> {
    let dialect = runner.dialect;
    let symbol = scopes.find_by_name(name, at)?;
    let definitions = scopes.defs(symbol);
    let Some(definition) = definitions.last() else {
        return if dialect == Dialect::Jest {
            None
        } else {
            Some(Resolved::Local)
        };
    };
    let vitest = dialect == Dialect::Vitest;
    if vitest && is_function(definition.node) && first_property_names(definition, name) {
        return Some(Resolved::TestContext);
    }
    if vitest
        && let Some(root) = extended_root(definition).filter(|root| root != name)
        && let Some((_, block)) = scopes.scope_of(symbol)
        && let Some(Resolved::Import { source, imported, .. }) = resolve_scope(scopes, block, &root, runner)
        && TEST_CASE_NAMES.contains(&imported.as_str())
    {
        return Some(Resolved::Import {
            source,
            imported,
            local: name.to_string(),
        });
    }
    if vitest && is_function(definition.node) && named_parameter_of_test(definition) {
        return Some(Resolved::TestContext);
    }
    match import_details(definition, runner) {
        Some((source, imported, local)) if local == name => Some(Resolved::Import {
            source,
            imported,
            local,
        }),
        _ => Some(Resolved::Local),
    }
}

/// `resolveVitestFn` with no `vitestImports` or `globalAliases` setting, and `resolveToJestFn` with the runner's package
/// as `globalPackage` and no `globalAliases` setting.
pub fn resolve_head(scopes: &Scopes, at: Node, name: &str, runner: Runner) -> Option<Head> {
    match resolve_scope(scopes, at, name, runner) {
        Some(Resolved::Local) => None,
        Some(Resolved::TestContext) => Some(Head {
            kind: HeadKind::TestContext,
            original: None,
            local: name.to_string(),
        }),
        Some(Resolved::Import {
            source,
            imported,
            local,
        }) => (source == runner.package).then_some(Head {
            kind: HeadKind::Import,
            original: Some(imported),
            local,
        }),
        None => Some(Head {
            kind: HeadKind::Global,
            original: None,
            local: name.to_string(),
        }),
    }
}
