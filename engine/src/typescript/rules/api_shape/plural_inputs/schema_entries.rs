//! `schema-entries`: the optional entries of an object schema built with zod, valibot, superstruct or typebox.
use super::{Input, InputSet, set_input};
use crate::typescript::rules::persistence::orm_bindings::static_key_name;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

static SCHEMA_MODULE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:zod|valibot|superstruct|@sinclair/typebox|typebox)(?:/|$)").expect("pattern"));
const OBJECT_FACTORIES: [&str; 5] = ["object", "strictObject", "looseObject", "Object", "type"];
const OPTIONAL_WRAPPERS: [&str; 4] = ["optional", "nullish", "exactOptional", "Optional"];
const OPTIONAL_METHODS: [&str; 3] = ["optional", "nullish", "default"];
const TRANSPARENT_METHODS: [&str; 3] = ["describe", "meta", "readonly"];
const ARRAY_FACTORIES: [&str; 2] = ["array", "Array"];
const ARRAY_CHECKS: [&str; 4] = ["min", "max", "length", "nonempty"];

pub struct Schemas<'a, 'v, 's> {
    pub scopes: &'v Scopes<'a, 's>,
    pub text: &'v str,
}

fn is_one(name: Option<&str>, names: &[&str]) -> bool {
    name.is_some_and(|name| names.contains(&name))
}

fn callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    let property = callee.node("property").filter(|property| property.is("Identifier"));
    property
        .filter(|_| callee.is("MemberExpression") && !callee.flag("computed"))
        .and_then(|property| property.name())
        .map(|name| name.into_owned())
}

impl<'v> Schemas<'_, 'v, '_> {
    fn imported_from_schema_module(&self, identifier: Node) -> bool {
        let by_name = || self.scopes.variable_by_name(&identifier.name()?, identifier.start());
        let Some(symbol) = self.scopes.variable_named(identifier).or_else(by_name) else {
            return false;
        };
        self.scopes.defs(symbol).iter().any(|definition| {
            let declaration = definition.node.parent().filter(|parent| parent.is("ImportDeclaration"));
            let source = declaration
                .and_then(|declaration| declaration.node("source"))
                .and_then(|source| source.text("value"));
            definition.kind == DefKind::ImportBinding && source.is_some_and(|source| SCHEMA_MODULE.is_match(&source))
        })
    }

    fn library_call_name(&self, node: Node) -> Option<String> {
        let callee = node.node("callee").filter(|_| node.is("CallExpression"))?;
        let root = if callee.is("MemberExpression") {
            callee.node("object")?
        } else {
            callee
        };
        (root.is("Identifier") && self.imported_from_schema_module(root))
            .then(|| callee_name(callee))
            .flatten()
    }

    fn method_call_name(&self, node: Node) -> Option<String> {
        let callee = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
        self.library_call_name(node)
            .is_none()
            .then(|| callee_name(callee))
            .flatten()
    }

    fn inner_schema(&self, node: Node<'v>) -> Option<(Node<'v>, bool)> {
        if !node.is("CallExpression") {
            return None;
        }
        let method = self.method_call_name(node);
        let callee = node.node("callee")?;
        let wraps = is_one(method.as_deref(), &OPTIONAL_METHODS) || is_one(method.as_deref(), &TRANSPARENT_METHODS);
        if wraps && callee.is("MemberExpression") {
            return Some((callee.node("object")?, is_one(method.as_deref(), &OPTIONAL_METHODS)));
        }
        let library = self.library_call_name(node);
        let optional = is_one(library.as_deref(), &OPTIONAL_WRAPPERS);
        let first = node.list("arguments").into_iter().next().flatten();
        first
            .filter(|_| optional || library.as_deref() == Some("pipe"))
            .map(|first| (first, optional))
    }

    fn unwrapped(&self, schema: Node<'v>) -> (Node<'v>, bool) {
        let (mut node, mut optional) = (schema, false);
        while let Some((inner, wrapped)) = self.inner_schema(node) {
            node = inner;
            optional |= wrapped;
        }
        (node, optional)
    }

    fn without_array_checks(&self, mut node: Node<'v>) -> Node<'v> {
        loop {
            let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"));
            match callee
                .and_then(|callee| callee.node("object"))
                .filter(|_| is_one(self.method_call_name(node).as_deref(), &ARRAY_CHECKS))
            {
                Some(object) => node = object,
                None => return node,
            }
        }
    }

    fn element_of(&self, schema: Node<'v>) -> Option<(Node<'v>, bool)> {
        let node = self.without_array_checks(schema);
        if !node.is("CallExpression") {
            return None;
        }
        let arguments = node.list("arguments");
        if let [Some(first)] = arguments.as_slice() {
            if is_one(self.library_call_name(node).as_deref(), &ARRAY_FACTORIES) {
                return Some(self.unwrapped(*first));
            }
        }
        let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"))?;
        let is_array_method = self.method_call_name(node).as_deref() == Some("array") && arguments.is_empty();
        is_array_method
            .then(|| callee.node("object").map(|object| self.unwrapped(object)))
            .flatten()
    }

    fn slice(&self, node: Node) -> String {
        self.text[node.start() as usize..node.end() as usize].to_string()
    }

    fn entry_input(&self, property: Node<'v>) -> Option<Input<'v>> {
        let (node, optional) = self.unwrapped(property.node("value")?);
        if !optional {
            return None;
        }
        let element = self.element_of(node).filter(|(_, optional)| !optional);
        Some(Input {
            node: property,
            start: property.start(),
            text: self.slice(node),
            element: element.map(|(element, _)| self.slice(element)),
        })
    }

    /// `schemaEntryInputs`: the optional entries of `z.object({...})` and the like.
    pub fn entry_inputs(&self, call: Node<'v>) -> InputSet<'v> {
        let mut inputs = InputSet::new();
        let shape = call
            .list("arguments")
            .into_iter()
            .next()
            .flatten()
            .filter(|shape| shape.is("ObjectExpression"));
        let callee = call.node("callee");
        let factory = callee.is_some_and(|callee| is_one(callee_name(callee).as_deref(), &OBJECT_FACTORIES));
        let Some(shape) =
            shape.filter(|_| factory && is_one(self.library_call_name(call).as_deref(), &OBJECT_FACTORIES))
        else {
            return inputs;
        };
        for property in shape
            .nodes("properties")
            .into_iter()
            .filter(|property| property.is("Property"))
        {
            let Some(name) = static_key_name(property) else {
                continue;
            };
            if let Some(input) = self.entry_input(property) {
                set_input(&mut inputs, name, input);
            }
        }
        inputs
    }
}
