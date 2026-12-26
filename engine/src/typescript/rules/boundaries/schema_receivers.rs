//! `module-bindings` and `schema-receivers` of the preset's library helpers: the validation libraries a file
//! accepts, where a name was imported or required from, and whether a value is built from a library.
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::time_zones::bindings::{
    Binding, destructured_property, is_from_packages, key_name, of_definition,
};
use regex::Regex;
use serde::Deserialize;
use std::borrow::Cow;
use std::sync::LazyLock;

static SCHEMA_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u:schema|codec|validat|type|ajv|struct|parser)").expect("pattern"));

/// A validation library as the preset describes it, given as a fact.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Library {
    pub packages: Vec<String>,
    pub any_receiver: Vec<String>,
    pub derived_receiver: Vec<String>,
    pub namespace: Vec<String>,
    pub imported: Vec<String>,
    pub transform: Vec<String>,
    pub factories: Vec<String>,
    pub callable: bool,
}

pub fn has(names: &[String], name: Option<&str>) -> bool {
    name.is_some_and(|name| names.iter().any(|known| known == name))
}

pub struct Receivers<'a, 'v, 's> {
    pub scopes: &'v Scopes<'a, 's>,
    pub text: &'v str,
}

impl<'v> Receivers<'_, 'v, '_> {
    /// `variableOf(...)?.defs`: `None` when no variable has the name.
    pub fn defs(&self, identifier: Node<'v>) -> Option<Vec<Def<'v>>> {
        variable_of(self.scopes, identifier).map(|symbol| self.scopes.defs(symbol))
    }

    pub fn library_binding(&self, identifier: Node<'v>, packages: &[String]) -> Option<Binding> {
        let packages: Vec<&str> = packages.iter().map(String::as_str).collect();
        self.defs(identifier)?
            .iter()
            .filter_map(of_definition)
            .find(|binding| is_from_packages(&binding.source, &packages))
    }

    /// `initializer`: the value of the one plain `name = value` declaration of the variable.
    pub fn initializer(&self, identifier: Node<'v>) -> Option<Node<'v>> {
        let defs = self.defs(identifier)?;
        let [only] = defs.as_slice() else { return None };
        let plain = only.kind == DefKind::Variable && only.node.node("id").is_some_and(|id| id.is("Identifier"));
        only.node.node("init").filter(|_| plain)
    }

    /// `destructuring`: the object and the property name of `const { name } = object`.
    pub fn destructuring(&self, identifier: Node<'v>) -> Option<(Node<'v>, String)> {
        let defs = self.defs(identifier)?;
        let [only] = defs.as_slice() else { return None };
        let pattern = only
            .node
            .node("id")
            .filter(|id| only.kind == DefKind::Variable && id.is("ObjectPattern"))?;
        let init = only.node.node("init").filter(|init| !is_require(*init))?;
        let method = destructured_property(pattern, only.name).and_then(key_name)?;
        Some((init, method))
    }

    /// `isUnresolved`: every declaration of the name is a parameter or an import (or it has none).
    pub fn is_unresolved(&self, identifier: Node<'v>) -> bool {
        self.defs(identifier)
            .unwrap_or_default()
            .iter()
            .all(|definition| matches!(definition.kind, DefKind::Parameter | DefKind::ImportBinding))
    }

    pub fn is_derived(&self, start: Option<Node<'v>>, packages: &[String]) -> bool {
        let mut pending: Vec<Option<Node<'v>>> = vec![start];
        let mut seen: Vec<Node<'v>> = Vec::new();
        let mut index = 0;
        while index < pending.len() {
            let current = pending[index];
            index += 1;
            let Some(node) = current.filter(|node| !seen.contains(node)) else {
                continue;
            };
            seen.push(node);
            match node.kind() {
                "Identifier" if self.library_binding(node, packages).is_some() => return true,
                "Identifier" => pending.push(self.initializer(node)),
                "MemberExpression" => pending.push(node.node("object")),
                "CallExpression" | "NewExpression" => pending.push(node.node("callee")),
                "AwaitExpression" => pending.push(node.node("argument")),
                _ => {}
            }
        }
        false
    }

    pub fn looks_like_schema(&self, receiver: Node) -> bool {
        SCHEMA_NAME.is_match(&self.text[receiver.start() as usize..receiver.end() as usize])
    }

    /// `hasLibraryType`: whether the type of the value is declared in one of the packages.
    pub fn has_library_type(&self, receiver: Node, packages: &[String]) -> bool {
        self.scopes
            .ask(|types| types.is_declared_in_package(receiver, packages))
    }

    pub fn is_namespace_receiver(&self, receiver: Node<'v>, packages: &[String]) -> bool {
        receiver.is("Identifier") && self.library_binding(receiver, packages).is_some()
    }
}

/// `requireSource(...) !== undefined`: `require` called with a literal first.
fn is_require(init: Node) -> bool {
    let call = if init.is("AwaitExpression") {
        init.node("argument")
    } else {
        Some(init)
    };
    let Some(call) = call.filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let callee = call
        .node("callee")
        .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("require"));
    callee
        && call
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .is_some_and(|first| first.is("Literal"))
}

pub fn is_schema_name(name: &str) -> bool {
    SCHEMA_NAME.is_match(name)
}

/// `methodNameOf`: the name after the dot, or a string in brackets.
pub fn method_name_of(member: Node) -> Option<String> {
    let property = member.node("property")?;
    if member.flag("computed") {
        return property
            .text("value")
            .filter(|_| {
                property.is("Literal")
                    && matches!(
                        property.get("value"),
                        crate::typescript::rules::support::view::Value::Text(..)
                    )
            })
            .map(Cow::into_owned);
    }
    property
        .name()
        .filter(|_| property.is("Identifier"))
        .map(Cow::into_owned)
}
