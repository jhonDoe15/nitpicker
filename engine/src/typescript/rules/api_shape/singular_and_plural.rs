//! `no-singular-and-plural-prop`: two optional inputs that pass one item or a list of the same item (`item` and
//! `items`), in component props, exported input types, optional parameters of exported functions and schema objects.

use super::plural_inputs::exported_functions::{exported_functions, parameter_of};
use super::plural_inputs::schema_entries::Schemas;
use super::plural_inputs::type_members::{Declarations, member_input_sets, typed_input};
use super::plural_inputs::{InputSet, plural_pairs, set_input};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const RULE: &str = "no-singular-and-plural-prop";
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

static INPUT_TYPE_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:Props|Options|Opts|Params|Parameters|Args|Arguments|Input|Request|Config|Settings)$")
        .expect("pattern")
});
static COMPONENT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z][A-Za-z0-9]*$").expect("pattern"));

fn is_jsx_value(expression: Option<Node>) -> bool {
    let mut pending: Vec<Node> = expression.into_iter().collect();
    while let Some(node) = pending.pop() {
        match node.kind() {
            "JSXElement" | "JSXFragment" => return true,
            "ConditionalExpression" => {
                pending.extend(node.node("consequent").into_iter().chain(node.node("alternate")))
            }
            "LogicalExpression" => pending.extend(node.node("left").into_iter().chain(node.node("right"))),
            _ => {}
        }
    }
    false
}

fn wrapper_callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    callee
        .node("property")
        .filter(|_| callee.has("property"))
        .and_then(|property| property.name())
        .map(|name| name.into_owned())
}

fn declarator_of(function: Node) -> Option<Node> {
    let parent = function.parent()?;
    let wrapped = parent.is("CallExpression")
        && parent
            .node("callee")
            .and_then(wrapper_callee_name)
            .is_some_and(|name| name == "memo" || name == "forwardRef");
    let parent = if wrapped { parent.parent()? } else { parent };
    (parent.is("VariableDeclarator") && parent.node("id").is_some_and(|id| id.is("Identifier"))).then_some(parent)
}

fn function_name(function: Node) -> Option<String> {
    let own = function.node("id").and_then(|id| id.name());
    own.or_else(|| declarator_of(function)?.node("id")?.name())
        .map(|name| name.into_owned())
}

fn annotation_of(node: Node) -> Option<Node> {
    node.node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"))
}

fn props_type_of(function: Node) -> Option<Node> {
    let first = function.list("params").into_iter().next().flatten();
    if let Some(annotation) = first.and_then(annotation_of) {
        return Some(annotation);
    }
    let declared = annotation_of(declarator_of(function)?.node("id")?).map(unparenthesized_type)?;
    declared
        .node("typeArguments")
        .and_then(|arguments| arguments.nodes("params").first().copied())
}

fn components<'v>(view_nodes: &[Node<'v>]) -> Vec<Node<'v>> {
    let mut returning: HashSet<u32> = HashSet::new();
    for node in view_nodes.iter().filter(|node| node.is("ReturnStatement")) {
        let owner = node.ancestors().find(|ancestor| FUNCTIONS.contains(&ancestor.kind()));
        if let Some(owner) = owner.filter(|_| is_jsx_value(node.node("argument"))) {
            returning.insert(owner.index);
        }
    }
    view_nodes
        .iter()
        .copied()
        .filter(|node| FUNCTIONS.contains(&node.kind()))
        .filter(|node| {
            let body = node.node("body");
            let expression_body = body.filter(|body| !body.is("BlockStatement"));
            returning.contains(&node.index) || is_jsx_value(expression_body)
        })
        .filter(|node| function_name(*node).is_some_and(|name| COMPONENT_NAME.is_match(&name)))
        .collect()
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let nodes: Vec<Node> = view.nodes().collect();
    let mut declarations = Declarations::new();
    let mut candidates: Vec<((u32, u8, i64), Node)> = Vec::new();
    let mut input_sets: Vec<InputSet> = Vec::new();
    let schemas = Schemas { scopes, text };
    for node in &nodes {
        let declared = match node.kind() {
            "TSTypeAliasDeclaration" => node.node("typeAnnotation").map(unparenthesized_type),
            "TSInterfaceDeclaration" => node.node("body"),
            "CallExpression" => {
                let inputs = schemas.entry_inputs(*node);
                if inputs.len() > 1 {
                    input_sets.push(inputs);
                }
                continue;
            }
            _ => continue,
        };
        let (Some(name), Some(declared)) = (node.node("id").and_then(|id| id.name()), declared) else {
            continue;
        };
        declarations.insert(name.to_string(), declared);
        let exported = node.parent().is_some_and(|parent| parent.is("ExportNamedDeclaration"));
        if INPUT_TYPE_NAME.is_match(&name) && exported {
            candidates.push(((node.start(), 0, 0), declared));
        }
    }
    for component in components(&nodes) {
        if let Some(props) = props_type_of(component) {
            candidates.push(((component.end(), 1, -i64::from(component.start())), props));
        }
    }
    candidates.sort_by_key(|(key, _)| *key);
    let mut candidates: Vec<Node> = candidates.into_iter().map(|(_, node)| node).collect();
    for function in exported_functions(view.program()) {
        let mut inputs = InputSet::new();
        for parameter in function.nodes("params") {
            let (name, annotation, optional) = parameter_of(parameter);
            if let (Some(name), Some(annotation), true) = (name, annotation, optional) {
                set_input(&mut inputs, name, typed_input(annotation, parameter, text));
            }
            candidates.extend(parameter_of(parameter).1);
        }
        input_sets.push(inputs);
    }
    for candidate in candidates {
        input_sets.extend(member_input_sets(candidate, &declarations, text));
    }
    let mut pairs: Vec<(Node, String, String, u32)> = Vec::new();
    for (singular, plural, node, start) in input_sets.iter().flat_map(plural_pairs) {
        match pairs.iter_mut().find(|(known, _, _, _)| *known == node) {
            Some(entry) => (entry.1, entry.2) = (singular, plural),
            None => pairs.push((node, singular, plural, start)),
        }
    }
    for (node, singular, plural, start) in pairs {
        let message = format!(
            "Optional `{singular}` and `{plural}` are two ways to pass the same data. Keep `{plural}` and pass a single item as a one-element array."
        );
        context.report_range(RULE, start, Some(node.end()), message);
    }
}
