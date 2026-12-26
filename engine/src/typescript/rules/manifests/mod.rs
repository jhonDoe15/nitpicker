//! `no-single-shape-manifest-field`: a package.json field npm accepts in several shapes read as only one of them.
mod fields;

use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use fields::{
    field_name_of, is_empty_list, is_manifest_name, is_manifest_type, is_single_shape_field, is_single_shape_member,
    leaves_of, unwrapped,
};
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const RULE: &str = "no-single-shape-manifest-field";
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];
const COMPARISONS: [&str; 4] = ["===", "!==", "==", "!="];

static PACKAGE_JSON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[\\/])package\.json$").expect("pattern"));
static GUARD_CALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:is|has|assert|ensure)[A-Z]").expect("pattern"));

struct Check<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
    text: &'a str,
}

fn first_def<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<(Node<'s>, Node<'s>)> {
    defs(scopes, identifier)
        .first()
        .map(|definition| (definition.node, definition.name))
}

fn type_of(identifier: Node) -> Option<Node> {
    identifier
        .node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"))
}

fn parsed_package_json(init: Option<Node>) -> bool {
    let Some(call) = init.and_then(|init| leaves_of(init).first().copied()) else {
        return false;
    };
    let Some(callee) = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    if name_of(callee.node("object")).as_deref() != Some("JSON")
        || name_of(callee.node("property")).as_deref() != Some("parse")
    {
        return false;
    }
    call.descendants().into_iter().any(|node| {
        node.is("Literal")
            && matches!(node.get("value"), Value::Text(..))
            && node.text("value").is_some_and(|value| PACKAGE_JSON.is_match(&value))
    })
}

impl<'s> Check<'_, '_, 's> {
    fn source(&self, node: Node) -> &str {
        &self.text[node.start() as usize..node.end() as usize]
    }

    fn is_manifest_variable(&self, node: Node<'s>) -> bool {
        let Some((definition, _)) = first_def(self.scopes, node) else {
            return false;
        };
        if definition.is("VariableDeclarator") {
            return is_manifest_type(definition.node("id").and_then(type_of))
                || parsed_package_json(definition.node("init"));
        }
        definition.has("params")
            && definition
                .nodes("params")
                .into_iter()
                .any(|param| param.is("Identifier") && param.name() == node.name() && is_manifest_type(type_of(param)))
    }

    fn is_manifest(&self, node: Node<'s>) -> bool {
        leaves_of(node).first().is_some_and(|plain| {
            is_manifest_name(*plain) || (plain.is("Identifier") && self.is_manifest_variable(*plain))
        })
    }

    fn declares_list(&self, leaf: Node<'s>) -> bool {
        let Some(object) = leaf
            .node("object")
            .map(unwrapped)
            .filter(|object| object.is("Identifier"))
        else {
            return false;
        };
        let Some((_, declared)) = first_def(self.scopes, object) else {
            return false;
        };
        let Some(literal) =
            type_of(declared).filter(|literal| declared.is("Identifier") && literal.is("TSTypeLiteral"))
        else {
            return false;
        };
        let field = field_name_of(leaf);
        literal.nodes("members").into_iter().any(|member| {
            member.is("TSPropertySignature")
                && name_of(member.node("key")) == field
                && field.is_some()
                && type_of(member)
                    .is_some_and(|annotation| annotation.is("TSArrayType") || annotation.is("TSTupleType"))
        })
    }

    fn manifest_field(&self, node: Node<'s>) -> Option<String> {
        let fields: Vec<Option<String>> = leaves_of(node)
            .into_iter()
            .filter(|leaf| !is_empty_list(*leaf))
            .map(|leaf| {
                let read = leaf.is("MemberExpression")
                    && leaf.node("object").is_some_and(|object| self.is_manifest(object))
                    && !self.declares_list(leaf);
                if read { field_name_of(leaf) } else { None }
            })
            .collect();
        let first = fields.first().cloned().flatten()?;
        (is_single_shape_field(&first) && fields.iter().all(Option::is_some)).then_some(first)
    }

    fn manifest_pattern(&self, node: Node<'s>) -> Option<Node<'s>> {
        let (definition, _) = first_def(self.scopes, node)?;
        let id = definition
            .node("id")
            .filter(|id| definition.is("VariableDeclarator") && id.is("ObjectPattern"))?;
        let init = definition.node("init")?;
        self.is_manifest(init).then_some(id)
    }

    fn destructured_field(&self, node: Node<'s>) -> Option<String> {
        let pattern = self.manifest_pattern(node)?;
        let property = pattern.nodes("properties").into_iter().find(|entry| {
            let target = entry.node("value").map(|value| {
                if value.is("AssignmentPattern") {
                    value.node("left").unwrap_or(value)
                } else {
                    value
                }
            });
            entry.is("Property")
                && !entry.flag("computed")
                && name_of(target).is_some()
                && name_of(target) == name_of(Some(node))
        })?;
        let key = name_of(property.node("key"))?;
        is_single_shape_field(&key).then_some(key)
    }

    fn alias_field(&self, node: Node<'s>) -> Option<String> {
        let definition = first_def(self.scopes, node).map(|(definition, _)| definition);
        let alias = definition.filter(|definition| {
            definition.is("VariableDeclarator") && definition.node("id").is_some_and(|id| id.is("Identifier"))
        });
        match alias.and_then(|definition| definition.node("init")) {
            Some(init) => self.manifest_field(init),
            None => self.destructured_field(node),
        }
    }

    fn narrowed(&self, scope: Node, subject: &str) -> bool {
        scope
            .descendants()
            .into_iter()
            .any(|node| shape_probe(node).is_some_and(|probe| self.source(probe).contains(subject)))
    }

    fn falls_back_to_object(&self, node: Node) -> bool {
        let mut current = node;
        while let Some(parent) = current
            .parent()
            .filter(|parent| parent.is("ChainExpression") && parent.node("expression") == Some(current))
        {
            current = parent;
        }
        let Some(parent) = current
            .parent()
            .filter(|parent| parent.is("LogicalExpression") && parent.node("left") == Some(current))
        else {
            return false;
        };
        let (Some(right), Some(object)) = (parent.node("right"), node.node("object")) else {
            return false;
        };
        self.source(right).contains(self.source(object))
    }
}

fn assignment_probe(node: Node) -> Option<Node> {
    let left = node.node("left")?;
    if left.is("MemberExpression") && !is_single_shape_field(&field_name_of(left).unwrap_or_default()) {
        None
    } else {
        Some(left)
    }
}

fn binary_probe(node: Node) -> Option<Node> {
    match node.text("operator").as_deref() {
        Some("instanceof") => node.node("left"),
        Some("in") => node.node("right"),
        Some(operator) if COMPARISONS.contains(&operator) => {
            let boolean = node
                .node("right")
                .is_some_and(|right| right.is("Literal") && matches!(right.get("value"), Value::Bool(_)));
            if boolean { node.node("left") } else { None }
        }
        _ => None,
    }
}

fn call_probe(node: Node) -> Option<Node> {
    let callee = node.node("callee")?;
    let (name, method) = if callee.is("MemberExpression") {
        (name_of(callee.node("object")), name_of(callee.node("property")))
    } else {
        (name_of(Some(callee)), Some(String::new()))
    };
    let tested = if method.as_deref() == Some("") {
        name.clone().unwrap_or_default()
    } else {
        method.clone().unwrap_or_default()
    };
    let guards =
        (name.as_deref() == Some("Array") && method.as_deref() == Some("isArray")) || GUARD_CALL.is_match(&tested);
    if guards {
        node.list("arguments").first().copied().flatten()
    } else {
        None
    }
}

fn shape_probe(node: Node) -> Option<Node> {
    match node.kind() {
        "UnaryExpression" => {
            if node.text("operator").as_deref() == Some("typeof") {
                node.node("argument")
            } else {
                None
            }
        }
        "AssignmentExpression" => assignment_probe(node),
        "BinaryExpression" => binary_probe(node),
        "CallExpression" => call_probe(node),
        _ => None,
    }
}

fn unwrapped_object(node: Node) -> Node {
    match leaves_of(node).as_slice() {
        [only] => *only,
        _ => node,
    }
}

fn message(field: &str, member: &str) -> String {
    format!(
        "npm accepts \"{field}\" of a package.json in more than one shape (a list or a boolean for bundleDependencies, a list or an object for workspaces, a string or a list for man), and \"{member}\" exists on only one of them, so a manifest in the other shape throws or reads undefined. Check Array.isArray(...) or typeof first and handle each shape."
    )
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let check = Check {
        scopes,
        text: context.file.text,
    };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("MemberExpression")) {
        let Some(member) = field_name_of(node) else { continue };
        let Some(object) = node.node("object").map(unwrapped_object) else {
            continue;
        };
        let field = if object.is("Identifier") {
            check.alias_field(object).or_else(|| check.manifest_field(object))
        } else {
            check.manifest_field(object)
        };
        let Some(field) = field.filter(|field| is_single_shape_member(field, &member)) else {
            continue;
        };
        let scope = node
            .ancestors()
            .find(|ancestor| FUNCTIONS.contains(&ancestor.kind()))
            .unwrap_or(view.program());
        let subject = if object.is("Identifier") {
            object.name().map_or_default(Cow::into_owned)
        } else {
            field.clone()
        };
        if !(check.narrowed(scope, &subject) || check.narrowed(scope, &field) || check.falls_back_to_object(node)) {
            found.push((node.start(), node.end(), message(&field, &member)));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
