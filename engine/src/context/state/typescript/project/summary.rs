use crate::context::state::typescript::owners::members;
use crate::typescript::rules::support::view::Node;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Class {
    pub file: usize,
    pub name: String,
    pub extends: Option<String>,
    pub fields: HashSet<String>,
    pub nominal: bool,
}

#[derive(Default)]
pub struct Summary {
    pub classes: Vec<Class>,
    pub imports: HashMap<String, (String, String)>,
    pub exports: HashMap<String, String>,
}

pub fn text(node: Node, key: &str) -> Option<String> {
    node.node(key).and_then(|it| it.text("name")).map(|it| it.into_owned())
}

pub fn hidden(member: Node) -> bool {
    let key = member.node("key").or_else(|| member.node("parameter"));
    key.is_some_and(|key| key.is("PrivateIdentifier")) || member.text("accessibility").is_some_and(|it| it == "private")
}

pub fn class_name(class: Node) -> Option<String> {
    let bound = class.parent().filter(|holder| holder.is("VariableDeclarator"));
    text(class, "id").or_else(|| bound.and_then(|holder| text(holder, "id")))
}

pub fn parameter_properties(class: Node) -> Vec<Node> {
    let constructor = members(class)
        .into_iter()
        .find(|it| it.text("kind").is_some_and(|it| it == "constructor"));
    let parameters = constructor
        .and_then(|it| it.node("value"))
        .map(|it| it.nodes("params"))
        .unwrap_or_default();
    parameters
        .into_iter()
        .filter(|it| it.is("TSParameterProperty"))
        .collect()
}

pub fn binding(property: Node) -> Option<Node> {
    let parameter = property.node("parameter")?;
    parameter.node("left").or(Some(parameter))
}

fn class(file: usize, node: Node) -> Class {
    let name = class_name(node).unwrap_or_default();
    let mut found = Class {
        file,
        name,
        extends: None,
        fields: HashSet::new(),
        nominal: false,
    };
    found.extends = node
        .node("superClass")
        .map(|it| it.text("name").map_or_else(String::new, |it| it.into_owned()));
    for member in members(node) {
        let instance = !member.flag("static") && !member.text("kind").is_some_and(|it| it == "constructor");
        let closed = hidden(member) || member.text("accessibility").is_some_and(|it| it == "protected");
        found.nominal |= instance && closed;
        if member.is("PropertyDefinition") && !hidden(member) {
            found.fields.extend(text(member, "key"));
        }
    }
    for property in parameter_properties(node) {
        found.nominal |=
            property.has("accessibility") && property.text("accessibility").is_some_and(|it| it != "public");
        let name = binding(property)
            .and_then(|it| it.text("name"))
            .filter(|_| !hidden(property));
        found.fields.extend(name.map(|it| it.into_owned()));
    }
    found
}

fn import(node: Node, into: &mut Summary) {
    let Some(source) = node.node("source").and_then(|it| it.text("value")) else {
        return;
    };
    for specifier in node.nodes("specifiers") {
        let Some(local) = text(specifier, "local") else {
            continue;
        };
        let imported = match specifier.kind() {
            "ImportDefaultSpecifier" => Some("default".to_string()),
            "ImportSpecifier" => text(specifier, "imported"),
            _ => None,
        };
        if let Some(imported) = imported {
            into.imports.insert(local, (source.to_string(), imported));
        }
    }
}

fn export(node: Node, into: &mut Summary) {
    let declared = node.node("declaration");
    if node.is("ExportDefaultDeclaration") {
        let name = declared.and_then(|it| text(it, "id").or_else(|| it.text("name").map(|it| it.into_owned())));
        into.exports.extend(name.map(|name| ("default".to_string(), name)));
        return;
    }
    if let Some(declared) = declared {
        let names = declared
            .nodes("declarations")
            .into_iter()
            .filter_map(|it| text(it, "id"));
        into.exports
            .extend(names.chain(text(declared, "id")).map(|name| (name.clone(), name)));
    }
    if node.node("source").is_some() {
        return;
    }
    for specifier in node.nodes("specifiers") {
        let pair = text(specifier, "exported").zip(text(specifier, "local"));
        into.exports.extend(pair);
    }
}

pub fn of(file: usize, program: Node) -> Summary {
    let mut found = Summary::default();
    for node in program.descendants() {
        match node.kind() {
            "ClassDeclaration" | "ClassExpression" => found.classes.push(class(file, node)),
            "ImportDeclaration" => import(node, &mut found),
            "ExportNamedDeclaration" | "ExportDefaultDeclaration" => export(node, &mut found),
            _ => {}
        }
    }
    found
}
