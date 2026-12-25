//! `json-schema-fields`: in a literal JSON Schema given to Ajv, fields that accept anything and objects that keep
//! unknown keys.
use super::forms::library;
use super::library_nodes::property_name;
use crate::typescript::rules::boundaries::schema_receivers::Receivers;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::time_zones::bindings::{is_from_packages, of_definition};
use crate::typescript::rules::writes::syntax::constant_initializer;

const SCHEMA_METHODS: [&str; 5] = ["compile", "compileAsync", "validate", "addSchema", "compileParser"];
const SCHEMA_LISTS: [&str; 4] = ["allOf", "anyOf", "oneOf", "prefixItems"];
const SCHEMA_MAPS: [&str; 2] = ["$defs", "definitions"];
const MAX_DEPTH: usize = 8;
const ADDITIONAL_PROPERTIES: &str = "additionalProperties";

pub struct Finding<'v> {
    pub loose: bool,
    pub node: Node<'v>,
    pub text: &'static str,
}

struct Entry<'v> {
    key: String,
    value: Node<'v>,
    property: Node<'v>,
}

/// `unwrapOf(node, TYPE_ASSERTIONS)`.
fn unwrapped(mut node: Node) -> Node {
    while matches!(
        node.kind(),
        "TSAsExpression" | "TSSatisfiesExpression" | "TSTypeAssertion"
    ) {
        match node.node("expression") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

impl<'v> Receivers<'_, 'v, '_> {
    fn is_ajv_constructor(&self, node: Node<'v>) -> bool {
        let Some(callee) = node
            .node("callee")
            .filter(|callee| node.is("NewExpression") && callee.is("Identifier"))
        else {
            return false;
        };
        let packages = library("ajv").packages;
        self.defs(callee)
            .iter()
            .flatten()
            .filter_map(of_definition)
            .any(|binding| is_from_packages(&binding.source, packages))
    }

    fn is_ajv_instance(&self, receiver: Node<'v>) -> bool {
        if self.is_ajv_constructor(unwrapped(receiver)) {
            return true;
        }
        if !receiver.is("Identifier") {
            return false;
        }
        match self.initializer(receiver) {
            Some(init) => self.is_ajv_constructor(unwrapped(init)),
            None => {
                self.is_unresolved(receiver)
                    && receiver
                        .name()
                        .is_some_and(|name| name.to_ascii_lowercase().contains("ajv"))
            }
        }
    }

    fn literal_schema(&self, node: Option<Node<'v>>) -> Option<Node<'v>> {
        let mut chain: Vec<Node<'v>> = node.map(unwrapped).into_iter().collect();
        let mut index = 0;
        while index < chain.len() {
            let current = chain[index];
            index += 1;
            let init = current
                .is("Identifier")
                .then(|| constant_initializer(self.scopes, current))
                .flatten();
            if let Some(init) = init.filter(|_| chain.len() <= MAX_DEPTH) {
                chain.push(unwrapped(init));
            }
        }
        chain.last().copied().filter(|last| last.is("ObjectExpression"))
    }

    /// `ajvSchemaArgument`: the literal schema given to an Ajv instance's compile or validate.
    pub fn ajv_schema_argument(&self, call: Node<'v>) -> Option<Node<'v>> {
        let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
        let method = property_name(callee);
        if !method.is_some_and(|method| SCHEMA_METHODS.contains(&method.as_str()))
            || !callee.node("object").is_some_and(|object| self.is_ajv_instance(object))
        {
            return None;
        }
        self.literal_schema(call.list("arguments").into_iter().next().flatten())
    }
}

fn entries(object: Node) -> Vec<Entry> {
    object
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("Property") && !property.flag("computed"))
        .filter_map(|property| {
            let key = property.node("key")?;
            let key = if key.is("Identifier") {
                key.name()
            } else {
                key.text("value")
            }
            .map(|name| name.into_owned())
            .unwrap_or_default();
            Some(Entry {
                key,
                value: unwrapped(property.node("value")?),
                property,
            })
        })
        .collect()
}

fn is_any_schema(node: Node) -> bool {
    (node.is("Literal") && node.get("value") == Value::Bool(true))
        || (node.is("ObjectExpression") && node.nodes("properties").is_empty())
}

fn object_values(node: Node) -> Vec<Node> {
    if node.is("ObjectExpression") {
        entries(node).into_iter().map(|entry| entry.value).collect()
    } else {
        Vec::new()
    }
}

fn child_schemas<'v>(key: &str, value: Node<'v>) -> Vec<Node<'v>> {
    if key == "items" || key == ADDITIONAL_PROPERTIES {
        return vec![value];
    }
    if SCHEMA_LISTS.contains(&key) && value.is("ArrayExpression") {
        return value.list("elements").into_iter().flatten().map(unwrapped).collect();
    }
    if SCHEMA_MAPS.contains(&key) || key == "patternProperties" {
        object_values(value)
    } else {
        Vec::new()
    }
}

fn schema_findings<'v>(schema: Node<'v>, findings: &mut Vec<Finding<'v>>) {
    for Entry { key, value, property } in entries(schema) {
        let loose = (key == ADDITIONAL_PROPERTIES && is_any_schema(value))
            || (key == "patternProperties" && object_values(value).into_iter().any(is_any_schema));
        if loose {
            let text = match (key == ADDITIONAL_PROPERTIES, value.is("Literal")) {
                (true, true) => "additionalProperties: true",
                (true, false) => "additionalProperties: {}",
                _ => "A patternProperties entry of {} or true",
            };
            findings.push(Finding {
                loose: true,
                node: property,
                text,
            });
        }
        if key != "properties" || !value.is("ObjectExpression") {
            continue;
        }
        for field in entries(value).into_iter().filter(|field| is_any_schema(field.value)) {
            let text = if field.value.is("Literal") {
                "The JSON Schema true"
            } else {
                "An empty JSON Schema {}"
            };
            if let Some(node) = field.property.node("value") {
                findings.push(Finding {
                    loose: false,
                    node,
                    text,
                });
            }
        }
    }
}

/// `jsonSchemaFindings`, breadth first through nested schemas.
pub fn json_schema_findings(root: Node) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut pending = vec![(root, 0)];
    let mut index = 0;
    while index < pending.len() {
        let (schema, depth) = pending[index];
        index += 1;
        if !schema.is("ObjectExpression") || depth > MAX_DEPTH {
            continue;
        }
        schema_findings(schema, &mut findings);
        for entry in entries(schema) {
            let children = if entry.key == "properties" {
                object_values(entry.value)
            } else {
                child_schemas(&entry.key, entry.value)
            };
            pending.extend(children.into_iter().map(|child| (child, depth + 1)));
        }
    }
    findings
}
