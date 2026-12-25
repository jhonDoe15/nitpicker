//! `@SuppressFBWarnings` as SpotBugs 4.9.8 honours it, measured by running it on lab classes. `value` names what to
//! hide: the start of a pattern name, or a pattern's abbreviation or category (`names.txt`), which `matchType` narrows.
//! An annotation on a member or local class also covers the classes of the file whose binary name starts with its own.

use super::{Context, names};
use crate::engine::source::{children, named_children, parent, walk};
use std::collections::HashMap;
use std::sync::LazyLock;
use tree_sitter::Node;

/// Each pattern's abbreviation and category.
static NAMES: LazyLock<HashMap<&str, (&str, &str)>> = LazyLock::new(|| {
    include_str!("names.txt")
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            Some((words.next()?, (words.next()?, words.next()?)))
        })
        .collect()
});

const DEPRECATED: &str = "edu.umd.cs.findbugs.annotations.SuppressWarnings";

const METHODS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
];

/// An annotated member or local class, or a method of one, under the binary name of that class.
pub(super) struct Reach<'a> {
    class: String,
    declaration: Node<'a>,
}

impl<'a> Context<'a> {
    /// Whether a declaration around the node, or a class whose name starts its class's name, hides the pattern.
    pub fn suppressed(&self, pattern: &str, node: Node) -> bool {
        let around = std::iter::successors(Some(node), |at| parent(*at))
            .any(|at| crate::java::errorprone::DECLARATIONS.contains(&at.kind()) && self.suppresses(at, pattern));
        around || self.reached(pattern, node, false)
    }

    /// Whether a method or constructor of the class, or of a class around it, hides a pattern that SpotBugs reports
    /// on the class or its fields rather than on a method.
    pub fn suppressed_by_methods(&self, pattern: &str, node: Node) -> bool {
        let around = std::iter::successors(Some(node), |at| parent(*at))
            .filter(|at| self.resolver.scope.names.contains_key(&at.id()))
            .any(|class| {
                methods(class)
                    .into_iter()
                    .any(|method| self.suppresses(method, pattern))
            });
        around || self.reached(pattern, node, true)
    }

    fn reached(&self, pattern: &str, node: Node, method: bool) -> bool {
        let reaches = self.reaches.get_or_init(|| self.gather_reaches());
        if reaches.is_empty() {
            return false;
        }
        let Some((_, own)) = self.class_of(node) else {
            return false;
        };
        reaches
            .iter()
            .filter(|reach| METHODS.contains(&reach.declaration.kind()) == method)
            .any(|reach| own.starts_with(&reach.class) && self.suppresses(reach.declaration, pattern))
    }

    /// The class the node is, or sits in, with its binary name.
    fn class_of<'t>(&self, node: Node<'t>) -> Option<(Node<'t>, String)> {
        std::iter::successors(Some(node), |at| parent(*at))
            .find_map(|at| Some((at, names::binary(self, self.resolver.scope.names.get(&at.id())?))))
    }

    fn gather_reaches(&self) -> Vec<Reach<'a>> {
        let mut found = Vec::new();
        if !self.file.text.contains("SuppressFBWarnings") && !self.file.text.contains("edu.umd.cs.findbugs") {
            return found;
        }
        walk(self.file.tree.root_node(), |node| {
            let method = METHODS.contains(&node.kind());
            if !(method || self.resolver.scope.names.contains_key(&node.id())) || !self.annotated(node) {
                return;
            }
            let Some((holder, class)) = self.class_of(node) else {
                return;
            };
            if parent(holder).and_then(|above| self.class_of(above)).is_some() {
                found.push(Reach {
                    class,
                    declaration: node,
                });
            }
        });
        found
    }

    fn annotations<'t>(&self, declaration: Node<'t>) -> Vec<Node<'t>> {
        let Some(modifiers) = crate::java::helpers::modifiers(declaration) else {
            return Vec::new();
        };
        children(modifiers)
            .into_iter()
            .filter(|annotation| matches!(annotation.kind(), "annotation" | "marker_annotation"))
            .filter(|annotation| {
                annotation
                    .child_by_field_name("name")
                    .is_some_and(|name| self.suppressing(self.text(name)))
            })
            .collect()
    }

    /// Any `SuppressFBWarnings`, and the deprecated `SuppressWarnings` of the SpotBugs annotations.
    fn suppressing(&self, name: &str) -> bool {
        name.rsplit('.').next() == Some("SuppressFBWarnings")
            || name == DEPRECATED
            || name == "SuppressWarnings" && self.imports_deprecated()
    }

    fn imports_deprecated(&self) -> bool {
        *self
            .deprecated_import
            .get_or_init(|| self.file.text.contains(&format!("import {DEPRECATED};")))
    }

    fn annotated(&self, declaration: Node) -> bool {
        !self.annotations(declaration).is_empty()
    }

    fn suppresses(&self, declaration: Node, pattern: &str) -> bool {
        self.annotations(declaration)
            .into_iter()
            .any(|annotation| self.hides(annotation, pattern))
    }

    fn hides(&self, annotation: Node, pattern: &str) -> bool {
        let mut values = Vec::new();
        let mut match_type = "";
        for argument in annotation
            .child_by_field_name("arguments")
            .map(named_children)
            .unwrap_or_default()
        {
            let pair = argument.kind() == "element_value_pair";
            let key = argument
                .child_by_field_name("key")
                .map_or("value", |key| self.text(key));
            let written = if pair {
                argument.child_by_field_name("value")
            } else {
                Some(argument)
            };
            let Some(written) = written else { continue };
            match key {
                "value" if written.kind() == "element_value_array_initializer" => {
                    values.extend(named_children(written));
                }
                "value" => values.push(written),
                "matchType" => match_type = self.text(written).rsplit('.').next().unwrap_or_default().trim(),
                _ => {}
            }
        }
        values.retain(|value| !value.kind().ends_with("comment"));
        values.is_empty()
            || values
                .into_iter()
                .any(|value| self.value_hides(value, match_type, pattern))
    }

    /// A constant the engine cannot resolve, such as one of a library it did not read, may name any pattern. Another
    /// expression it cannot fold names none.
    fn value_hides(&self, value: Node, match_type: &str, pattern: &str) -> bool {
        let unresolved = || matches!(value.kind(), "identifier" | "field_access");
        self.resolver
            .constant_string(value)
            .map_or_else(unresolved, |value| matches(match_type, &value, pattern))
    }
}

fn methods(class: Node) -> Vec<Node> {
    let anonymous = || children(class).into_iter().find(|part| part.kind() == "class_body");
    let Some(body) = class.child_by_field_name("body").or_else(anonymous) else {
        return Vec::new();
    };
    let members = super::place::members(body);
    members
        .into_iter()
        .filter(|member| METHODS.contains(&member.kind()))
        .collect()
}

/// A regular expression the engine cannot compile hides nothing.
fn matches(match_type: &str, value: &str, pattern: &str) -> bool {
    let (abbreviation, category) = NAMES.get(pattern).copied().unwrap_or_default();
    let names = [pattern, abbreviation, category];
    match match_type {
        "EXACT" => names.contains(&value),
        "REGEX" => whole(value).is_some_and(|regex| names.iter().any(|name| regex.is_match(name).unwrap_or(false))),
        _ => {
            pattern.starts_with(value)
                || [abbreviation, category]
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(value))
        }
    }
}

/// The expression matching only what `value` matches whole, if `value` is one on its own.
fn whole(value: &str) -> Option<fancy_regex::Regex> {
    fancy_regex::Regex::new(value).ok()?;
    fancy_regex::Regex::new(&format!("^(?:{value})$")).ok()
}
