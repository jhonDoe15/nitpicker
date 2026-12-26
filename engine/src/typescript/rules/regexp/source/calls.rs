//! The `RegExp(...)` and `new RegExp(...)` calls the plugin checks: `ReferenceTracker.iterateGlobalReferences` of
//! eslint-utils for `RegExp`, through aliases, destructuring, the global objects and the expressions that pass a value
//! through, each call once per path that reaches it.
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::static_value::{coerce::string_of, static_value};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::{Semantic, SymbolId};
use std::borrow::Cow;

/// The names ESLint's global scope declares for the file, of those the tracker reads.
pub struct Globals {
    pub names: Vec<String>,
}

impl Globals {
    /// From the `regexp/globals` setting, a comma-separated list; `RegExp` and `globalThis` without one.
    pub fn of(setting: Option<&str>) -> Globals {
        let names = setting
            .unwrap_or("RegExp,globalThis")
            .split(',')
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect();
        Globals { names }
    }

    fn declared(&self, name: &str) -> bool {
        self.names.iter().any(|known| known == name)
    }
}

const GLOBAL_OBJECTS: [&str; 4] = ["global", "globalThis", "self", "window"];

#[derive(Clone, Copy, PartialEq)]
enum Level {
    Root,
    RegExp,
}

struct Tracker<'s, 'a, 'v> {
    scopes: &'s Scopes<'a, 'v>,
    stack: Vec<SymbolId>,
    found: Vec<Node<'v>>,
}

/// The calls, in the order the tracker yields them.
pub fn regexp_calls<'v>(semantic: &Semantic, scopes: &Scopes<'_, 'v>, globals: &Globals) -> Vec<Node<'v>> {
    let mut tracker = Tracker {
        scopes,
        stack: Vec::new(),
        found: Vec::new(),
    };
    let roots =
        std::iter::once(("RegExp", Level::RegExp)).chain(GLOBAL_OBJECTS.iter().map(|name| (*name, Level::Root)));
    for (name, level) in roots {
        if !globals.declared(name) || written_global(semantic, name) {
            continue;
        }
        for identifier in scopes.through(name) {
            tracker.property_references(identifier, level);
        }
    }
    tracker.found
}

/// `isModifiedGlobal` for a global the file does not declare: whether the file writes it.
fn written_global(semantic: &Semantic, name: &str) -> bool {
    let scoping = semantic.scoping();
    let mut references = scoping
        .root_unresolved_references()
        .iter()
        .filter(|(found, _)| found.as_str() == name);
    references.any(|(_, ids)| ids.iter().any(|id| scoping.get_reference(*id).flags().is_write()))
}

/// `isPassThrough`: the parent hands the node's value on as it is.
fn passes_through(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    match parent.kind() {
        "ConditionalExpression" => parent.node("consequent") == Some(node) || parent.node("alternate") == Some(node),
        "LogicalExpression" | "ChainExpression" => true,
        "SequenceExpression" => parent.nodes("expressions").last() == Some(&node),
        "TSAsExpression"
        | "TSSatisfiesExpression"
        | "TSTypeAssertion"
        | "TSNonNullExpression"
        | "TSInstantiationExpression" => true,
        _ => false,
    }
}

/// `getPropertyName` of eslint-utils without a scope: a computed key counts only when it names no variable, since
/// without a scope nothing a name holds is known.
fn key_name(scopes: &Scopes, holder: Node, key: Node) -> Option<String> {
    if holder.flag("computed") || key.is("Literal") {
        if key.is("Identifier") || key.subtree().any(|inner| inner.is("Identifier")) {
            return None;
        }
        return string_of(&static_value(scopes, key)?);
    }
    if key.is("PrivateIdentifier") {
        return None;
    }
    key.name().map(Cow::into_owned)
}

impl<'v> Tracker<'_, '_, 'v> {
    fn property_references(&mut self, root: Node<'v>, level: Level) {
        let mut node = root;
        while passes_through(node) {
            let Some(parent) = node.parent() else { return };
            node = parent;
        }
        let Some(parent) = node.parent() else { return };
        match parent.kind() {
            "MemberExpression" if parent.node("object") == Some(node) => {
                let key = parent
                    .node("property")
                    .and_then(|property| key_name(self.scopes, parent, property));
                if level == Level::Root && key.as_deref() == Some("RegExp") {
                    self.property_references(parent, Level::RegExp);
                }
            }
            "CallExpression" | "NewExpression" if parent.node("callee") == Some(node) && level == Level::RegExp => {
                self.found.push(parent);
            }
            "AssignmentExpression" if parent.node("right") == Some(node) => {
                if let Some(left) = parent.node("left") {
                    self.lhs_references(left, level);
                }
                self.property_references(parent, level);
            }
            "AssignmentPattern" if parent.node("right") == Some(node) => {
                if let Some(left) = parent.node("left") {
                    self.lhs_references(left, level);
                }
            }
            "VariableDeclarator" if parent.node("init") == Some(node) => {
                if let Some(id) = parent.node("id") {
                    self.lhs_references(id, level);
                }
            }
            _ => {}
        }
    }

    fn lhs_references(&mut self, pattern: Node<'v>, level: Level) {
        match pattern.kind() {
            "Identifier" => {
                if let Some(symbol) = self.scopes.declared_named(pattern) {
                    self.variable_references(symbol, level);
                }
            }
            "ObjectPattern" if level == Level::Root => {
                for property in pattern.nodes("properties") {
                    let key = property
                        .node("key")
                        .filter(|_| property.is("Property"))
                        .and_then(|key| key_name(self.scopes, property, key));
                    if key.as_deref() == Some("RegExp")
                        && let Some(value) = property.node("value")
                    {
                        self.lhs_references(value, Level::RegExp);
                    }
                }
            }
            "AssignmentPattern" => {
                if let Some(left) = pattern.node("left") {
                    self.lhs_references(left, level);
                }
            }
            _ => {}
        }
    }

    fn variable_references(&mut self, symbol: SymbolId, level: Level) {
        if self.stack.contains(&symbol) {
            return;
        }
        self.stack.push(symbol);
        for reference in self.scopes.references_with_types(symbol) {
            if reference.read {
                self.property_references(reference.identifier, level);
            }
        }
        self.stack.pop();
    }
}
