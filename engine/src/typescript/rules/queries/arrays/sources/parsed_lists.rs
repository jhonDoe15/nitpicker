//! `arrays/sources/parsed-lists.mts`: a value parsed with a zod schema of the file that limits its array.
use super::super::bounds::same_size_source;
use crate::typescript::rules::queries::chains::{Step, chain_steps};
use crate::typescript::rules::queries::in_memory::rows::returned_expression;
use crate::typescript::rules::queries::libraries::QueryScope;
use crate::typescript::rules::security_values::{call_name, is_function_node, resolve_constant, static_key, unwrapped};
use crate::typescript::rules::support::view::Node;

const PARSERS: [&str; 2] = ["parse", "parseAsync"];
const SAFE_PARSERS: [&str; 2] = ["safeParse", "safeParseAsync"];
const OBJECT_STEPS: [&str; 5] = ["object", "strictObject", "looseObject", "extend", "safeExtend"];
const LIMIT_STEPS: [&str; 2] = ["max", "length"];
const NEW_VALUE_STEPS: [&str; 3] = ["transform", "pipe", "preprocess"];
const ARRAY: &str = "array";
const MAX_PARTS: usize = 5;

fn named(step: &Step, names: &[&str]) -> bool {
    step.name.as_deref().is_some_and(|name| names.contains(&name))
}

fn is_zod(scope: &QueryScope, root: Node) -> bool {
    let binding = root.name().and_then(|name| scope.module.binding(&name));
    binding.is_some_and(|binding| binding.source == "zod" || binding.source.starts_with("zod/"))
}

fn own_field<'s>(object: Option<Node<'s>>, name: &str) -> Option<Node<'s>> {
    let target = object.map(unwrapped).filter(|target| target.is("ObjectExpression"))?;
    let found = target
        .nodes("properties")
        .into_iter()
        .rfind(|property| static_key(*property).as_deref() == Some(name))?;
    found.node("value")
}

/// `keepsSize`: a `transform` whose callback gives as many items as it got, or fewer.
fn keeps_size(step: &Step) -> bool {
    let callback = step
        .call
        .nodes("arguments")
        .first()
        .copied()
        .filter(|callback| named(step, &["transform"]) && is_function_node(*callback));
    let Some(callback) = callback else { return false };
    let given = callback.nodes("params").first().and_then(|given| given.name());
    let Some(mut value) = returned_expression(callback).map(unwrapped) else {
        return false;
    };
    for _ in 1..MAX_PARTS {
        let flattened = value.is("CallExpression") && call_name(value).as_deref() == Some("flatMap");
        match same_size_source(value).filter(|_| !flattened) {
            Some(source) => value = source,
            None => break,
        }
    }
    given.is_some() && value.name() == given
}

/// `schemaSteps`: the steps that build a schema, also those of the constants it starts from.
fn schema_steps<'s>(scope: &QueryScope<'_, '_, 's>, schema: Node<'s>) -> Vec<Step<'s>> {
    let mut steps: Vec<Step> = Vec::new();
    let mut part = schema;
    for _ in 0..MAX_PARTS {
        let Some(target) = resolve_constant(scope.module.scopes, Some(part)) else {
            break;
        };
        let shape = chain_steps(target);
        steps.splice(0..0, shape.steps);
        if is_zod(scope, shape.root) {
            return if steps
                .iter()
                .any(|step| named(step, &NEW_VALUE_STEPS) && !keeps_size(step))
            {
                Vec::new()
            } else {
                steps
            };
        }
        if !shape.root.is("Identifier") {
            break;
        }
        part = shape.root;
    }
    Vec::new()
}

fn field_schema<'s>(scope: &QueryScope<'_, '_, 's>, schema: Node<'s>, name: &str) -> Option<Node<'s>> {
    let steps = schema_steps(scope, schema)
        .into_iter()
        .rev()
        .filter(|step| named(step, &OBJECT_STEPS));
    let mut fields = steps.map(|step| {
        own_field(
            resolve_constant(scope.module.scopes, step.call.nodes("arguments").first().copied()),
            name,
        )
    });
    fields.find_map(|field| field)
}

fn is_limited_schema<'s>(scope: &QueryScope<'_, '_, 's>, schema: Node<'s>) -> bool {
    let steps = schema_steps(scope, schema);
    let made = steps.iter().rposition(|step| named(step, &[ARRAY]));
    made.is_some_and(|made| steps[made + 1..].iter().any(|step| named(step, &LIMIT_STEPS)))
}

/// `parsesLimitedList`: whether `call` parses a value with a zod schema that limits the size of the array under `path`.
pub fn parses_limited_list<'s>(scope: &QueryScope<'_, '_, 's>, call: Node<'s>, path: &[String]) -> bool {
    let Some(step) = chain_steps(call).steps.pop() else {
        return false;
    };
    let safe = named(&step, &SAFE_PARSERS);
    if !safe && !named(&step, &PARSERS) {
        return false;
    }
    let fields = match path.split_first() {
        Some((first, rest)) if safe && first == "data" => rest,
        _ if safe => return false,
        _ => path,
    };
    let schema = fields
        .iter()
        .try_fold(step.object, |current, name| field_schema(scope, current, name));
    schema.is_some_and(|schema| is_limited_schema(scope, schema))
}
