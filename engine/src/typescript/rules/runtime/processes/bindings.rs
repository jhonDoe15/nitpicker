//! `subprocessBindings` and `withPromisified` of `subprocess-bindings.mts`: the names a file gives the functions of
//! the child process modules.
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::{
    ModuleBindings, imported_callee_name, module_bindings,
};

const SUBPROCESS_MODULES: [&str; 4] = ["child_process", "node:child_process", "execa", "cross-spawn"];

/// `subprocessBindings`: the module bindings, and the default imports of `execa` and `cross-spawn`.
pub fn subprocess_bindings(program: Node) -> ModuleBindings {
    let mut bindings = module_bindings(program, &SUBPROCESS_MODULES);
    for statement in program
        .nodes("body")
        .into_iter()
        .filter(|statement| statement.is("ImportDeclaration"))
    {
        let name = match statement
            .node("source")
            .and_then(|source| source.text("value"))
            .as_deref()
        {
            Some("execa") => "execa",
            Some("cross-spawn") => "spawn",
            _ => continue,
        };
        for specifier in statement
            .nodes("specifiers")
            .into_iter()
            .filter(|specifier| specifier.is("ImportDefaultSpecifier"))
        {
            if let Some(local) = specifier.node("local").and_then(|local| local.name()) {
                bindings.named.insert(local.into_owned(), name.to_string());
            }
        }
    }
    bindings
}

/// `isPromisify`: `promisify` or a member named `promisify`.
pub fn is_promisify(callee: Node) -> bool {
    (callee.is("Identifier") && callee.name().as_deref() == Some("promisify"))
        || (callee.is("MemberExpression")
            && callee.node("property").and_then(|property| property.name()).as_deref() == Some("promisify"))
}

/// The name a call of `promisify(wrapped)` gives the process function it wraps.
pub fn promisified_name(call: Node, bindings: &ModuleBindings) -> Option<String> {
    let wrapped = call.nodes("arguments").first().copied()?;
    imported_callee_name(wrapped, bindings)
}

/// `withPromisified`: the bindings, and the top level `const name = promisify(wrapped)` declarations over them.
pub fn with_promisified(program: Node, bindings: &ModuleBindings) -> ModuleBindings {
    let mut named = bindings.named.clone();
    let declarators = program
        .nodes("body")
        .into_iter()
        .filter(|statement| statement.is("VariableDeclaration"))
        .flat_map(|statement| statement.nodes("declarations"));
    for declarator in declarators {
        let Some(id) = declarator.node("id").filter(|id| id.is("Identifier")) else {
            continue;
        };
        let Some(init) = declarator.node("init").filter(|init| init.is("CallExpression")) else {
            continue;
        };
        let name = promisified_name(init, bindings);
        if let (true, Some(name), Some(local)) = (init.node("callee").is_some_and(is_promisify), name, id.name()) {
            named.insert(local.into_owned(), name);
        }
    }
    ModuleBindings {
        named,
        namespaces: bindings.namespaces.clone(),
    }
}
