//! `isItemStable` and `isIterableStable`: the loop never changes its item or the list it walks, so the calls of
//! every pass can run before the loop.
use super::invariants::MUTATING_METHODS;
use crate::typescript::rules::config_lookups::env_reads::const_definition;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::type_flags as f;
use std::cell::RefCell;

const DELETE: &str = "delete";
const READING_METHODS: [&str; 19] = [
    "toString",
    "toLowerCase",
    "toUpperCase",
    "trim",
    "startsWith",
    "endsWith",
    "includes",
    "indexOf",
    "join",
    "slice",
    "at",
    "get",
    "has",
    "hasOwnProperty",
    "toISOString",
    "getTime",
    "valueOf",
    "localeCompare",
    "concat",
];
const COLLECTING_METHODS: [&str; 4] = ["push", "unshift", "add", "set"];
const PURE_FUNCTIONS: [&str; 16] = [
    "String",
    "Number",
    "Boolean",
    "BigInt",
    "parseInt",
    "parseFloat",
    "isNaN",
    "Array.isArray",
    "Number.isInteger",
    "Number.isFinite",
    "JSON.stringify",
    "Object.keys",
    "Object.values",
    "Object.entries",
    "Object.hasOwn",
    "Object.is",
];
const SCALAR_FLAGS: u32 = f::STRING_LIKE | f::NUMBER_LIKE | f::BOOLEAN_LIKE | f::BIG_INT_LIKE | f::NULL | f::UNDEFINED;
const PATTERNS: [&str; 4] = ["ArrayPattern", "ObjectPattern", "RestElement", "AssignmentPattern"];

/// The loop body and the repeated call, whose own uses never count.
#[derive(Clone, Copy)]
pub struct LoopScope<'v> {
    pub body: Node<'v>,
    pub target: Node<'v>,
}

pub struct Uses<'c, 'a, 'v> {
    pub text: &'c str,
    pub scopes: &'c Scopes<'a, 'v>,
    pub types: &'c RefCell<Types>,
}

fn is_transparent(parent: Node, top: Node) -> bool {
    (parent.is("MemberExpression") && parent.node("object") == Some(top))
        || parent.is("TSNonNullExpression")
        || parent.is("ChainExpression")
}

fn use_of(identifier: Node) -> (Node, Node) {
    let mut top = identifier;
    for parent in identifier.ancestors() {
        if !is_transparent(parent, top) {
            return (top, parent);
        }
        top = parent;
    }
    (top, identifier.parent().unwrap_or(identifier))
}

fn method_name(top: Node) -> String {
    let property = top
        .node("property")
        .filter(|property| top.is("MemberExpression") && property.is("Identifier"));
    property
        .and_then(|property| property.name())
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

impl<'v> Uses<'_, '_, 'v> {
    fn source(&self, node: Node) -> &str {
        &self.text[node.start() as usize..node.end() as usize]
    }

    fn is_scalar(&self, node: Node) -> bool {
        self.types.borrow_mut().has_only_type_flags(node, SCALAR_FLAGS)
    }

    fn is_harmless_call(&self, call: Node) -> bool {
        let Some(callee) = call.node("callee") else {
            return false;
        };
        let text = self.source(callee);
        PURE_FUNCTIONS.contains(&text)
            || text.starts_with("console.")
            || text.starts_with("Math.")
            || COLLECTING_METHODS.contains(&method_name(callee).as_str())
    }

    fn is_unsafe_call_use(&self, top: Node, parent: Node) -> bool {
        if parent.is("CallExpression") && parent.node("callee") == Some(top) {
            let method = method_name(top);
            return MUTATING_METHODS.contains(&method.as_str()) || !READING_METHODS.contains(&method.as_str());
        }
        if parent.is("NewExpression") {
            return !self.is_scalar(top);
        }
        parent.is("CallExpression") && !self.is_harmless_call(parent) && !self.is_scalar(top)
    }

    fn is_unsafe_other_use(&self, top: Node, parent: Node) -> bool {
        match parent.kind() {
            "AssignmentExpression" => parent.node("left") == Some(top) || !self.is_scalar(top),
            "UpdateExpression" => true,
            "UnaryExpression" => parent.text("operator").as_deref() == Some(DELETE),
            "VariableDeclarator" => parent.node("init") == Some(top) && !self.is_scalar(top),
            "Property" => parent.parent().is_some_and(|holder| holder.is("ObjectPattern")),
            kind => PATTERNS.contains(&kind) || kind == "ForOfStatement",
        }
    }

    fn is_unsafe_use(&self, identifier: Node) -> bool {
        let (top, parent) = use_of(identifier);
        if parent.is("CallExpression") || parent.is("NewExpression") {
            self.is_unsafe_call_use(top, parent)
        } else {
            self.is_unsafe_other_use(top, parent)
        }
    }

    /// `isItemStable`: outside the repeated call, the loop only reads the item, by plain reading methods.
    pub fn is_item_stable(&self, item: Node, scope: LoopScope) -> bool {
        let Some(variable) = self.scopes.variable_named(item) else {
            return true;
        };
        self.scopes
            .references(variable)
            .into_iter()
            .filter(|reference| {
                scope.body.contains(reference.identifier) && !scope.target.contains(reference.identifier)
            })
            .all(|reference| {
                reference.identifier.is("Identifier") && !reference.write && !self.is_unsafe_use(reference.identifier)
            })
    }

    fn is_pure_call(&self, call: Node) -> bool {
        let method = call.node("callee").map(method_name).unwrap_or_default();
        self.is_harmless_call(call) || READING_METHODS.contains(&method.as_str())
    }

    /// `isIterableStable`: the list is a `const` local, or the loop calls nothing else but pure functions.
    pub fn is_iterable_stable(&self, iterable: Node, scope: LoopScope) -> bool {
        if iterable.is("Identifier") && const_definition(self.scopes, iterable).is_some() {
            return true;
        }
        scope.body.descendants().into_iter().all(|node| {
            let called = matches!(
                node.kind(),
                "CallExpression" | "NewExpression" | "TaggedTemplateExpression"
            );
            !called || scope.target.contains(node) || (node.is("CallExpression") && self.is_pure_call(node))
        })
    }
}
