//! `require-moved-tsconfig-type-roots`: a tsconfig that extends another config, written with `JSON.stringify` into a
//! temporary folder without `compilerOptions.typeRoots` (or `types`).
use super::{find_variable, in_temp, name_of_call, property_named, resolve_from, resolved_values};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "require-moved-tsconfig-type-roots";
const MESSAGE: &str = "This tsconfig extends another config but is written to a temporary folder. TypeScript derives the default typeRoots from the folder of the config it opens (the node_modules/@types folders above it), so from here they are not the project's and global types such as jest are not found. Write the type roots of the original config into compilerOptions.typeRoots.";
const WRITERS: [&str; 2] = ["writeFile", "writeFileSync"];
const MAX_STRINGS_DEPTH: usize = 6;

static TSCONFIG_FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[\\/])tsconfig[^\\/]*\.json$").expect("pattern"));

fn is_stringify(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        let callee = node.node("callee");
        node.is("CallExpression")
            && callee.is_some_and(|callee| {
                callee.is("MemberExpression")
                    && callee
                        .node("object")
                        .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("JSON"))
            })
            && name_of_call(node) == "stringify"
    })
}

fn literal_object<'v>(scopes: &Scopes<'_, 'v>, node: Option<Node<'v>>) -> Option<Node<'v>> {
    resolve_from(scopes, node, 0).filter(|value| {
        value.is("ObjectExpression")
            && !value
                .nodes("properties")
                .iter()
                .any(|property| property.is("SpreadElement"))
    })
}

fn string_operands(value: Node) -> Vec<Node> {
    match value.kind() {
        "TemplateLiteral" => value.nodes("expressions"),
        "AwaitExpression" => value.node("argument").into_iter().collect(),
        "BinaryExpression" => value.node("left").into_iter().chain(value.node("right")).collect(),
        "CallExpression" => value.nodes("arguments"),
        _ => Vec::new(),
    }
}

fn own_strings(value: Node) -> Vec<String> {
    if value.is("Literal") {
        let text = matches!(value.get("value"), Value::Text(..));
        return if text {
            value.text("value").map(|text| text.into_owned()).into_iter().collect()
        } else {
            Vec::new()
        };
    }
    if !value.is("TemplateLiteral") {
        return Vec::new();
    }
    value
        .nodes("quasis")
        .into_iter()
        .map(|quasi| match quasi.get("value") {
            Value::Node(index) => quasi
                .view
                .at(index)
                .text("cooked")
                .map_or_else(|| "null".to_string(), |cooked| cooked.into_owned()),
            _ => "undefined".to_string(),
        })
        .collect()
}

fn names_tsconfig(scopes: &Scopes, target: Node) -> bool {
    resolved_values(scopes, target, string_operands, MAX_STRINGS_DEPTH)
        .into_iter()
        .flat_map(own_strings)
        .any(|part| TSCONFIG_FILE.is_match(&part))
}

fn extends_sibling(config: Node) -> bool {
    let value = property_named(config, "extends").and_then(|property| property.node("value"));
    value.is_some_and(|value| {
        value.is("Literal")
            && matches!(value.get("value"), Value::Text(..))
            && value.text("value").is_some_and(|text| text.starts_with("./"))
    })
}

fn access_root(identifier: Node) -> Node {
    let mut root = identifier;
    while let Some(parent) = root
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(root))
    {
        root = parent;
    }
    root
}

fn is_mutated(scopes: &Scopes, node: Option<Node>) -> bool {
    let Some(symbol) = node
        .filter(|node| node.is("Identifier"))
        .and_then(|node| find_variable(scopes, node))
    else {
        return false;
    };
    scopes.references(symbol).iter().any(|reference| {
        let root = access_root(reference.identifier);
        let parent = root.parent();
        let assigned = root != reference.identifier
            && parent.is_some_and(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(root));
        let merged = parent.is_some_and(|parent| {
            parent.is("CallExpression")
                && name_of_call(parent) == "assign"
                && parent.list("arguments").first().copied().flatten() == Some(root)
        });
        assigned || merged
    })
}

fn lacks_type_roots(scopes: &Scopes, config: Node) -> bool {
    let Some(options) = property_named(config, "compilerOptions") else {
        return true;
    };
    literal_object(scopes, options.node("value"))
        .is_some_and(|body| property_named(body, "typeRoots").is_none() && property_named(body, "types").is_none())
}

fn is_moved_extending_config(scopes: &Scopes, target: Node, content: Option<Node>) -> bool {
    let serialized = resolve_from(scopes, content, 0);
    if !is_stringify(serialized) {
        return false;
    }
    let argument = serialized.and_then(|call| call.list("arguments").first().copied().flatten());
    let Some(config) = literal_object(scopes, argument) else {
        return false;
    };
    names_tsconfig(scopes, target)
        && !extends_sibling(config)
        && !is_mutated(scopes, argument)
        && property_named(config, "extends").is_some()
        && lacks_type_roots(scopes, config)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for call in view
        .nodes()
        .filter(|node| node.is("CallExpression") && WRITERS.contains(&name_of_call(*node).as_str()))
    {
        let arguments = call.list("arguments");
        let Some(target) = arguments.first().copied().flatten() else {
            continue;
        };
        if in_temp(scopes, target) && is_moved_extending_config(scopes, target, arguments.get(1).copied().flatten()) {
            found.push((call.start(), call.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
