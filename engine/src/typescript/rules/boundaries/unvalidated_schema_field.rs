//! `no-unvalidated-schema-field`: schema fields that let any value through (`z.unknown()`, `Joi.any()`, an empty
//! JSON Schema, a typia type member of `unknown`, a class-validator field with presence decorators only) and object
//! schemas that keep unknown keys.
use super::schema_fields::field_walk::Leaf;
use super::schema_fields::forms::{SchemaLibrary, is_shape_method, library};
use super::schema_fields::library_nodes::property_name;
use super::schema_fields::typed_fields::opaque_type_fields;
use super::schema_receivers::Receivers;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-unvalidated-schema-field";
const CLASS_VALIDATOR_EXAMPLE: &str = "@IsString() @MinLength(1) or @IsEmail()";
const TYPIA_EXAMPLE: &str = "string & tags.MinLength<1> or string & tags.Format<'email'>";

fn unvalidated(factory: &str, example: &str) -> String {
    format!(
        "{factory} lets any value of this field through unchecked. Validate the field in the schema, e.g. {example}. An exception fits only when the field is genuinely opaque."
    )
}

fn loose(form: &str, allowed: &str) -> String {
    format!(
        "{form} lets unknown keys through unvalidated. Use {allowed}. An exception fits only when the extra keys are genuinely opaque."
    )
}

fn leaf_message(leaf: &Leaf) -> String {
    if leaf.cast {
        return "z.custom() without a check function is a cast, not a validator. Pass the check, z.custom<T>((value) => ...), or build the schema from validating parts. An exception fits only when the value is genuinely opaque.".to_string();
    }
    unvalidated(&leaf.display, leaf.library.forms.example)
}

/// `shapeValues`: the field values of an object schema; arktype nests plain objects as fields.
fn shape_values<'v>(shape: Node<'v>, owner: Option<&'static SchemaLibrary>) -> Vec<Node<'v>> {
    let nests = owner.is_some_and(|owner| owner.forms.string_leaves.is_some());
    let mut values = Vec::new();
    let mut pending = vec![shape];
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        let properties: Vec<Node> = current
            .nodes("properties")
            .into_iter()
            .filter(|property| property.is("Property"))
            .collect();
        for value in properties.iter().filter_map(|property| property.node("value")) {
            if nests && value.is("ObjectExpression") {
                if !pending.contains(&value) {
                    pending.push(value);
                }
                continue;
            }
            values.push(value);
        }
    }
    values
}

impl<'v> Receivers<'_, 'v, '_> {
    fn shape_findings(&self, node: Node<'v>, found: &mut Vec<(Node<'v>, String)>) {
        let owner = match self.called_export(node) {
            Some(called) if called.library.forms.objects.contains(&called.name.as_str()) => Some(called.library),
            Some(_) => return,
            None if node
                .node("callee")
                .is_some_and(|callee| is_shape_method(property_name(callee).as_deref())) =>
            {
                None
            }
            None => return,
        };
        let Some(shape) = node
            .list("arguments")
            .into_iter()
            .next()
            .flatten()
            .filter(|shape| shape.is("ObjectExpression"))
        else {
            return;
        };
        for value in shape_values(shape, owner) {
            if let Some(leaf) = self.unvalidated_root(Some(value), owner) {
                found.push((value, leaf_message(&leaf)));
            }
        }
    }

    fn call_findings(&self, node: Node<'v>, program: Node<'v>, found: &mut Vec<(Node<'v>, String)>) {
        if let Some((form, library)) = self.loose_form(node) {
            found.push((node, loose(form.form, library.forms.allowed)));
        }
        self.shape_findings(node, found);
        if let Some(schema) = self.ajv_schema_argument(node) {
            let ajv = &library("ajv").forms;
            for finding in super::schema_fields::json_schema::json_schema_findings(schema) {
                let text = if finding.loose {
                    loose(finding.text, ajv.allowed)
                } else {
                    unvalidated(finding.text, ajv.example)
                };
                found.push((finding.node, text));
            }
        }
        if let Some(kind) = self.typia_type_argument(node) {
            for (member, field) in opaque_type_fields(program, kind) {
                let text = &self.text[field.start() as usize..field.end() as usize];
                found.push((member, unvalidated(&format!("The type {text}"), TYPIA_EXAMPLE)));
            }
        }
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let receivers = Receivers {
        scopes,
        text: context.file.text,
    };
    let mut found: Vec<(Node, String)> = Vec::new();
    for node in view.nodes() {
        match node.kind() {
            "CallExpression" => receivers.call_findings(node, view.program(), &mut found),
            "PropertyDefinition" | "AccessorProperty" => {
                if let Some(decorators) = receivers.presence_only_decorators(node) {
                    found.push((
                        node,
                        unvalidated(&format!("{decorators} alone"), CLASS_VALIDATOR_EXAMPLE),
                    ));
                }
            }
            _ => {}
        }
    }
    let reports: Vec<(u32, u32, String)> = found
        .into_iter()
        .map(|(node, text)| (node.start(), node.end(), text))
        .collect();
    for (start, end, text) in reports {
        context.report_range(RULE, start, Some(end), text);
    }
}
