//! `module-bindings`: which compiler API function a callee names, through imports of `typescript`,
//! `require('typescript')`, destructuring and aliases.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::{ScopeId, Semantic, SymbolId};

const MODULE: &str = "typescript";
const MAX_ALIAS_DEPTH: usize = 3;

#[derive(Clone, PartialEq)]
pub enum Binding {
    Namespace,
    Named(String),
}

/// The file's scopes as the module bindings ask about them.
pub struct Lookup<'c, 'a, 's> {
    pub semantic: &'c Semantic<'a>,
    pub scopes: &'c Scopes<'a, 's>,
}

fn is_require(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("CallExpression")
            && node
                .node("callee")
                .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("require"))
    })
}

/// `isModuleLoad`: `require(...)` or `import(...)`, awaited or not.
pub fn is_module_load(node: Option<Node>) -> bool {
    let mut node = node;
    while let Some(awaited) = node.filter(|node| node.is("AwaitExpression")) {
        node = awaited.node("argument");
    }
    is_require(node) || node.is_some_and(|node| node.is("ImportExpression"))
}

fn is_typescript_text(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("Literal")
            && match node.get("value") {
                Value::Text(..) => node.text("value").as_deref() == Some(MODULE),
                _ => false,
            }
    })
}

fn is_typescript_require(node: Node) -> bool {
    is_require(Some(node)) && is_typescript_text(node.list("arguments").first().copied().flatten())
}

fn import_binding(node: Node) -> Option<Binding> {
    let source = || node.parent().and_then(|declaration| declaration.node("source"));
    match node.kind() {
        "ImportSpecifier" => {
            let imported = node.node("imported").and_then(|imported| imported.name())?;
            let from =
                node.parent().is_some_and(|parent| parent.is("ImportDeclaration")) && is_typescript_text(source());
            from.then(|| Binding::Named(imported.into_owned()))
        }
        "ImportDefaultSpecifier" | "ImportNamespaceSpecifier" => {
            is_typescript_text(source()).then_some(Binding::Namespace)
        }
        _ => {
            let reference = node
                .node("moduleReference")
                .filter(|reference| reference.is("TSExternalModuleReference"))?;
            is_typescript_text(reference.node("expression")).then_some(Binding::Namespace)
        }
    }
}

struct Alias<'v> {
    declarator: Node<'v>,
    local: String,
}

impl<'s> Lookup<'_, '_, 's> {
    /// `scope.set.get(name)` along the chain from a scope.
    fn find(&self, name: &str, scope: ScopeId) -> Option<SymbolId> {
        let scoping = self.semantic.scoping();
        scoping.scope_ancestors(scope).find_map(|scope| {
            scoping
                .get_binding(scope, name.into())
                .filter(|symbol| !self.scopes.only_dotted_namespace_head(*symbol))
        })
    }

    /// `resolution` folded by `throughAlias`: the binding a name has, followed through at most three aliases.
    pub fn binding_of(&self, name: &str, at: Node) -> Option<Binding> {
        let mut aliases: Vec<Alias> = Vec::new();
        let (mut name, mut scope, mut depth) = (name.to_string(), None, 0);
        let root = loop {
            if depth > MAX_ALIAS_DEPTH {
                break None;
            }
            let found = match scope {
                Some(scope) => self.find(&name, scope),
                None => self.scopes.find_by_name(&name, at),
            };
            let Some(symbol) = found else { break None };
            let definitions = self.scopes.defs(symbol);
            let [definition] = definitions.as_slice() else {
                break None;
            };
            if definition.kind == DefKind::ImportBinding {
                break import_binding(definition.node);
            }
            let declarator = definition.node;
            let Some(init) = declarator.node("init").filter(|_| declarator.is("VariableDeclarator")) else {
                break None;
            };
            aliases.push(Alias {
                declarator,
                local: name.clone(),
            });
            if is_typescript_require(init) {
                break Some(Binding::Namespace);
            }
            let Some(next) = init.name().filter(|_| init.is("Identifier")) else {
                break None;
            };
            (name, scope, depth) = (
                next.into_owned(),
                Some(self.semantic.scoping().symbol_scope_id(symbol)),
                depth + 1,
            );
        };
        aliases
            .iter()
            .rev()
            .fold(root, |inner, alias| through_alias(alias, inner))
    }
}

fn pattern_key(pattern: Node, local: &str) -> Option<String> {
    pattern.nodes("properties").into_iter().find_map(|property| {
        let (key, value) = (property.node("key")?, property.node("value")?);
        let matches = property.is("Property")
            && !property.flag("computed")
            && key.is("Identifier")
            && value.is("Identifier")
            && value.name().as_deref() == Some(local);
        if matches {
            key.name().map(|name| name.into_owned())
        } else {
            None
        }
    })
}

fn through_alias(alias: &Alias, from: Option<Binding>) -> Option<Binding> {
    let id = alias.declarator.node("id")?;
    match from {
        None => None,
        Some(from) if id.is("Identifier") => Some(from),
        Some(Binding::Namespace) if id.is("ObjectPattern") => pattern_key(id, &alias.local).map(Binding::Named),
        Some(_) => None,
    }
}

/// `apiName`: the compiler function a callee names.
pub fn api_name(lookup: &Lookup, callee: Node, at: Node) -> Option<String> {
    if callee.is("Identifier") {
        return match lookup.binding_of(&callee.name()?, at)? {
            Binding::Named(name) => Some(name),
            Binding::Namespace => None,
        };
    }
    let (object, property) = (callee.node("object")?, callee.node("property")?);
    let plain = callee.is("MemberExpression")
        && !callee.flag("computed")
        && object.is("Identifier")
        && property.is("Identifier");
    if plain && lookup.binding_of(&object.name()?, at)? == Binding::Namespace {
        property.name().map(|name| name.into_owned())
    } else {
        None
    }
}
