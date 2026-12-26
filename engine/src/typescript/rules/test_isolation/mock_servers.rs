//! Which names are `setupServer()` of `msw/node`, also through an import from a project module, and what a
//! `listen` call says about unhandled requests.
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ImportDeclarationSpecifier, Program, Statement, VariableDeclaration,
};
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

const PACKAGE: &str = "msw/node";
const FACTORY: &str = "setupServer";

/// Whether the module sees to unmatched requests itself: an event listener, or a handler for every address.
pub fn guards_unhandled(text: &str) -> bool {
    static GUARD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"request:unhandled|\bhttp\.all\(\s*(?:['"]\*['"]|/\.\*/)"#).expect("regex"));
    GUARD.is_match(text)
}

pub enum Choice {
    /// No option, or one that lets the request through.
    Passes,
    /// An error, a function, or a value the rule cannot read.
    Other,
}

impl Choice {
    pub fn passes(&self) -> bool {
        matches!(self, Choice::Passes)
    }
}

pub fn unhandled_choice(call: Node) -> Choice {
    let Some(options) = call.list("arguments").first().copied().flatten() else {
        return Choice::Passes;
    };
    if !options.is("ObjectExpression") {
        return Choice::Other;
    }
    let mut chosen = Choice::Passes;
    for property in options.nodes("properties") {
        if !property.is("Property") || property.flag("computed") {
            return Choice::Other;
        }
        let Some(key) = property.node("key") else {
            return Choice::Other;
        };
        let name = key.name().or_else(|| key.text("value"));
        if name.as_deref() != Some("onUnhandledRequest") {
            continue;
        }
        let value = property.node("value");
        let text = value
            .filter(|value| value.is("Literal") && matches!(value.get("value"), Value::Text(..)))
            .and_then(|value| value.text("value"));
        chosen = match text.as_deref() {
            Some("warn" | "bypass") => Choice::Passes,
            _ => Choice::Other,
        };
    }
    chosen
}

/// Whether the name is a server: declared here from the factory, or imported from a module that declares it so.
pub fn is_server<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>, path: &str) -> bool {
    let Some(definition) = defs(scopes, identifier).into_iter().next() else {
        return false;
    };
    match definition.kind {
        DefKind::Variable => {
            let callee = definition
                .node
                .node("init")
                .filter(|init| init.is("CallExpression"))
                .and_then(|init| init.node("callee"));
            callee
                .filter(|callee| callee.is("Identifier"))
                .is_some_and(|callee| is_factory(scopes, callee))
        }
        DefKind::ImportBinding => {
            let Some(declaration) = definition.node.parent().filter(|parent| parent.is("ImportDeclaration")) else {
                return false;
            };
            let Some(specifier) = declaration.node("source").and_then(|source| source.text("value")) else {
                return false;
            };
            let imported = definition.node.node("imported").and_then(|imported| imported.name());
            imported.is_some_and(|name| exports_server(&specifier, path, &name))
        }
        _ => false,
    }
}

fn is_factory<'s>(scopes: &Scopes<'_, 's>, callee: Node<'s>) -> bool {
    let Some(definition) = defs(scopes, callee).into_iter().next() else {
        return false;
    };
    let imported = definition.node.node("imported").and_then(|imported| imported.name());
    let source = definition
        .node
        .parent()
        .and_then(|declaration| declaration.node("source"))
        .and_then(|source| source.text("value"));
    imported.as_deref() == Some(FACTORY) && source.as_deref() == Some(PACKAGE)
}

fn exports_server(specifier: &str, containing: &str, name: &str) -> bool {
    let Some(file) = Modules::shared().project_file(specifier, Path::new(containing)) else {
        return false;
    };
    let Ok(text) = crate::engine::encoding::read_typescript(&file) else {
        note_unread(&file);
        return false;
    };
    !guards_unhandled(&text)
        && text.contains(FACTORY)
        && with_side_parsed(&file.to_string_lossy(), &text, |parsed| declares(parsed.program, name)).unwrap_or(false)
}

fn factory_name<'a>(program: &'a Program) -> Option<&'a str> {
    program.body.iter().find_map(|statement| {
        let Statement::ImportDeclaration(import) = statement else {
            return None;
        };
        let specifiers = import.specifiers.as_ref().filter(|_| import.source.value == PACKAGE)?;
        specifiers.iter().find_map(|specifier| match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(one) if one.imported.name() == FACTORY => {
                Some(one.local.name.as_str())
            }
            _ => None,
        })
    })
}

fn creates(declaration: &VariableDeclaration, name: &str, factory: &str) -> bool {
    declaration.declarations.iter().any(|declarator| {
        let BindingPattern::BindingIdentifier(id) = &declarator.id else {
            return false;
        };
        let Some(Expression::CallExpression(call)) = &declarator.init else {
            return false;
        };
        id.name == name && matches!(&call.callee, Expression::Identifier(callee) if callee.name == factory)
    })
}

/// Whether the module exports `name` as a server it creates at its top level.
fn declares(program: &Program, name: &str) -> bool {
    let Some(factory) = factory_name(program) else {
        return false;
    };
    let local = |statement: &Statement| {
        matches!(
            statement,
            Statement::VariableDeclaration(found) if creates(found, name, factory)
        )
    };
    let exported_here = program.body.iter().any(|statement| {
        let Statement::ExportDeclaration(export) = statement else {
            return false;
        };
        matches!(&export.declaration, Declaration::VariableDeclaration(found) if creates(found, name, factory))
    });
    let listed = program.body.iter().any(|statement| {
        let Statement::ExportNamedDeclaration(export) = statement else {
            return false;
        };
        export
            .specifiers
            .iter()
            .any(|one| one.exported.name() == name && one.local.name() == name)
    });
    exported_here || (listed && program.body.iter().any(local))
}
