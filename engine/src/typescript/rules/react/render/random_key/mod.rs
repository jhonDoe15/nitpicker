//! `react-no-random-key`: a `key` built from randomness or the clock, directly, through a constant or a helper.
mod generators;

use crate::typescript::resolve::Modules;
use crate::typescript::rules::Context;
use crate::typescript::rules::react::jsx::attribute_named;
use crate::typescript::rules::react::{defs_of, is_function, name_of, own_nodes, string_of};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use generators::{Binding, export_generates, generator_call, is_generator_module};
use std::path::Path;

const RULE: &str = "react-no-random-key";

fn message(call: &str) -> String {
    format!(
        "Do not build a `key` from `{call}()`: it changes on every render and remounts the row. Use a stable id from \
         the item (`key={{todo.id}}`) and generate ids when the item is created. An exception fits only when \
         remounting on every render is intended."
    )
}

fn member_chain(node: Node) -> Option<(Node, Vec<String>)> {
    let mut pending = vec![node];
    let mut at = 0;
    while let Some(current) = pending.get(at).copied() {
        at += 1;
        if current.is("MemberExpression") && !current.flag("computed") {
            pending.extend(current.node("object"));
        }
    }
    let root = pending.last().copied().filter(|root| root.is("Identifier"))?;
    let names = pending
        .iter()
        .rev()
        .filter_map(|part| {
            name_of(if part.is("MemberExpression") {
                part.node("property")
            } else {
                Some(*part)
            })
        })
        .collect();
    Some((root, names))
}

fn import_of(scopes: &Scopes, identifier: Node) -> Binding {
    let Some(definitions) = defs_of(scopes, identifier).filter(|definitions| !definitions.is_empty()) else {
        return Binding::default();
    };
    let declaration = definitions
        .iter()
        .find(|definition| definition.kind == DefKind::ImportBinding)
        .and_then(|definition| definition.node.parent())
        .filter(|parent| parent.is("ImportDeclaration"));
    Binding {
        bound: true,
        source: declaration
            .and_then(|declaration| declaration.node("source"))
            .and_then(string_of),
    }
}

fn generator_name(scopes: &Scopes, callee: Node) -> Option<String> {
    let (root, names) = member_chain(callee)?;
    generator_call(&names, &import_of(scopes, root))
}

fn is_clock_read(scopes: &Scopes, node: Node) -> bool {
    node.node("callee").is_some_and(|callee| {
        callee.is("Identifier")
            && callee.name().as_deref() == Some("Date")
            && node.list("arguments").is_empty()
            && !import_of(scopes, callee).bound
    })
}

fn local_function<'s>(definition: Option<&Def<'s>>) -> Option<Node<'s>> {
    let definition = definition?;
    match definition.kind {
        DefKind::FunctionName => Some(definition.node).filter(|node| is_function(*node)),
        DefKind::Variable => definition.node.node("init").filter(|init| is_function(*init)),
        _ => None,
    }
}

fn returned_expressions(function: Node) -> Vec<Node> {
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    let found = own_nodes(body);
    found
        .into_iter()
        .filter(|node| node.is("ReturnStatement"))
        .filter_map(|node| node.node("argument"))
        .collect()
}

fn imported_helper_generates(definition: &Def, filename: &str) -> bool {
    let Some(declaration) = definition.node.parent().filter(|parent| parent.is("ImportDeclaration")) else {
        return false;
    };
    let Some(source) = declaration.node("source").and_then(string_of) else {
        return false;
    };
    let imported = definition
        .node
        .node("imported")
        .filter(|_| definition.node.is("ImportSpecifier"));
    let Some(name) = imported
        .filter(|imported| imported.is("Identifier"))
        .and_then(|imported| imported.name())
    else {
        return false;
    };
    if is_generator_module(&source) {
        return false;
    }
    Modules::shared()
        .project_file(&source, Path::new(filename))
        .is_some_and(|target| export_generates(&target, &name))
}

fn helper_generates(scopes: &Scopes, callee: Node, filename: &str) -> bool {
    let definitions = defs_of(scopes, callee).unwrap_or_default();
    let definition = definitions.first();
    if let Some(local) = local_function(definition) {
        return returned_expressions(local)
            .into_iter()
            .any(|expression| first_found_in(expression, |node| directly_generated_by(scopes, node)).is_some());
    }
    definition.is_some_and(|definition| {
        definition.kind == DefKind::ImportBinding && imported_helper_generates(definition, filename)
    })
}

fn directly_generated_by(scopes: &Scopes, node: Node) -> Option<String> {
    if node.is("NewExpression") {
        return is_clock_read(scopes, node).then(|| "new Date".to_string());
    }
    if node.is("CallExpression") {
        generator_name(scopes, node.node("callee")?)
    } else {
        None
    }
}

fn generated_by(scopes: &Scopes, node: Node, filename: &str) -> Option<String> {
    let direct = directly_generated_by(scopes, node);
    if direct.is_none() && node.is("CallExpression") {
        let callee = node.node("callee").filter(|callee| callee.is("Identifier"))?;
        if helper_generates(scopes, callee, filename) {
            return name_of(Some(callee));
        }
    }
    direct
}

fn first_found_in(root: Node, generated_of: impl Fn(Node) -> Option<String>) -> Option<String> {
    let mut pending = vec![root];
    let mut at = 0;
    while let Some(node) = pending.get(at).copied() {
        at += 1;
        if let Some(call) = generated_of(node) {
            return Some(call);
        }
        if !is_function(node) {
            pending.extend(node.children());
        }
    }
    None
}

/// Whether the variable's own scope is a function: not the module, a static block or a namespace.
fn declared_in_function(declarator: Node) -> bool {
    let owner = declarator.ancestors().find(|ancestor| {
        is_function(*ancestor) || matches!(ancestor.kind(), "Program" | "StaticBlock" | "TSModuleBlock")
    });
    owner.is_some_and(is_function)
}

fn generated_constant(scopes: &Scopes, identifier: Node, filename: &str) -> Option<String> {
    let definitions = defs_of(scopes, identifier)?;
    let definition = definitions.first()?;
    let declaration = definition
        .node
        .parent()
        .filter(|_| definition.kind == DefKind::Variable)?;
    if declaration.text("kind").as_deref() != Some("const") || !declared_in_function(definition.node) {
        return None;
    }
    let init = definition.node.node("init")?;
    first_found_in(init, |node| generated_by(scopes, node, filename))
}

fn in_key_attribute(node: Node) -> bool {
    let Some(owner) = node.ancestors().find(|ancestor| ancestor.is("JSXAttribute")) else {
        return false;
    };
    owner.parent().and_then(|opening| attribute_named(opening, "key")) == Some(owner)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let filename = context.file.path;
    for node in view.nodes() {
        let (call, reported) = match node.kind() {
            "JSXAttribute" => {
                let expression = node
                    .node("value")
                    .filter(|value| value.is("JSXExpressionContainer"))
                    .and_then(|value| value.node("expression"));
                let key = node.parent().and_then(|opening| attribute_named(opening, "key")) == Some(node);
                match expression.filter(|expression| key && expression.is("Identifier")) {
                    Some(expression) => (generated_constant(scopes, expression, filename), expression),
                    None => continue,
                }
            }
            "CallExpression" | "NewExpression" => (
                in_key_attribute(node)
                    .then(|| generated_by(scopes, node, filename))
                    .flatten(),
                node,
            ),
            _ => continue,
        };
        if let Some(call) = call {
            context.report_range(RULE, reported.start(), Some(reported.end()), message(&call));
        }
    }
}
