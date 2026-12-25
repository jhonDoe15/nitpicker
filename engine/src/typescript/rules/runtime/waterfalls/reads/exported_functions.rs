//! `project-reads/exported-functions.mts`: the function a file exports under a name, or the import it forwards to.
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

pub enum Found<'v> {
    Function(Node<'v>),
    Forwarded { specifier: String, name: String },
}

fn name_text(node: Option<Node>) -> Option<String> {
    let node = node?;
    if node.is("Identifier") {
        node.name().map(Cow::into_owned)
    } else {
        crate::typescript::rules::react::string_of(node)
    }
}

fn declared_function<'v>(declaration: Option<Node<'v>>, name: &str) -> Option<Node<'v>> {
    let declaration = declaration?;
    if declaration.is("FunctionDeclaration") {
        return declaration
            .node("id")
            .and_then(|id| id.name())
            .is_some_and(|id| id == name)
            .then_some(declaration);
    }
    if !declaration.is("VariableDeclaration") || declaration.text("kind").as_deref() != Some("const") {
        return None;
    }
    let declarator = declaration.nodes("declarations").into_iter().find(|declarator| {
        declarator
            .node("id")
            .is_some_and(|id| id.is("Identifier") && id.name().is_some_and(|id| id == name))
    })?;
    declarator.node("init").filter(|init| is_function_node(*init))
}

fn imported_binding<'v>(statement: Node<'v>, name: &str) -> Option<Found<'v>> {
    if !statement.is("ImportDeclaration") || statement.text("importKind").as_deref() == Some("type") {
        return None;
    }
    let imported = statement.nodes("specifiers").into_iter().find(|specifier| {
        specifier.is("ImportSpecifier")
            && specifier
                .node("local")
                .and_then(|local| local.name())
                .is_some_and(|local| local == name)
    })?;
    let specifier = crate::typescript::rules::react::string_of(statement.node("source")?)?;
    Some(Found::Forwarded {
        specifier,
        name: name_text(imported.node("imported"))?,
    })
}

fn local_function<'v>(program: Node<'v>, name: &str) -> Option<Found<'v>> {
    for statement in program.nodes("body") {
        let declaration = if statement.is("ExportNamedDeclaration") {
            statement.node("declaration")
        } else {
            Some(statement)
        };
        if let Some(function) = declared_function(declaration, name) {
            return Some(Found::Function(function));
        }
        if let Some(forwarded) = imported_binding(statement, name) {
            return Some(forwarded);
        }
    }
    None
}

fn default_export(program: Node<'_>) -> Option<Found<'_>> {
    let statement = program
        .nodes("body")
        .into_iter()
        .find(|each| each.is("ExportDefaultDeclaration"))?;
    let declaration = statement.node("declaration")?;
    if is_function_node(declaration) {
        return Some(Found::Function(declaration));
    }
    if declaration.is("Identifier") {
        local_function(program, &declaration.name()?)
    } else {
        None
    }
}

fn listed_export<'v>(statement: Node<'v>, program: Node<'v>, name: &str) -> Option<Found<'v>> {
    let specifier = statement.nodes("specifiers").into_iter().find(|each| {
        name_text(each.node("exported")).is_some_and(|exported| exported == name)
            && statement.text("exportKind").as_deref() != Some("type")
    })?;
    let local = name_text(specifier.node("local"))?;
    match statement.node("source") {
        None => local_function(program, &local),
        Some(source) => Some(Found::Forwarded {
            specifier: crate::typescript::rules::react::string_of(source)?,
            name: local,
        }),
    }
}

/// `exportedFunction`.
pub fn exported_function<'v>(program: Node<'v>, name: &str) -> Option<Found<'v>> {
    if name == "default" {
        return default_export(program);
    }
    for statement in program
        .nodes("body")
        .into_iter()
        .filter(|statement| statement.is("ExportNamedDeclaration"))
    {
        if let Some(function) = declared_function(statement.node("declaration"), name) {
            return Some(Found::Function(function));
        }
        if let Some(found) = listed_export(statement, program, name) {
            return Some(found);
        }
    }
    None
}
