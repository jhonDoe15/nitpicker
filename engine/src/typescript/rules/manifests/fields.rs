//! `manifest-fields.mts`: the package.json fields npm accepts in several shapes, and how a value reads as a manifest.
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const LIST_METHODS: [&str; 13] = ["includes", "indexOf", "map", "filter", "forEach", "some", "every", "find", "reduce", "flatMap", "join", "push", "length"];
const NULLISH_WRAPPERS: [&str; 3] = ["ChainExpression", "TSNonNullExpression", "TSAsExpression"];

static MANIFEST_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:manifest|pkg|pkgJson|packageJson|packageJsonContent)$|(?:Manifest|PackageJson)$").expect("pattern"));
static MANIFEST_TYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:PackageJson|PackageManifest|NormalizedPackageJson)$").expect("pattern"));

pub fn is_single_shape_field(field: &str) -> bool {
    matches!(field, "bundleDependencies" | "bundledDependencies" | "workspaces" | "man")
}

/// `SINGLE_SHAPE_MEMBERS.get(field)?.has(member)`.
pub fn is_single_shape_member(field: &str, member: &str) -> bool {
    match field {
        "bundleDependencies" | "bundledDependencies" => LIST_METHODS.contains(&member),
        "workspaces" => LIST_METHODS.contains(&member) || member == "packages",
        "man" => LIST_METHODS.contains(&member) && !matches!(member, "includes" | "indexOf" | "length"),
        _ => false,
    }
}

pub fn name_of(node: Option<Node>) -> Option<String> {
    node.and_then(|node| node.name()).map(|name| name.into_owned())
}

/// `unwrapped`: looks through `?.`, `!` and `as`.
pub fn unwrapped(node: Node) -> Node {
    let mut current = node;
    while NULLISH_WRAPPERS.contains(&current.kind()) {
        match current.node("expression") {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}

pub fn field_name_of(member: Node) -> Option<String> {
    let property = member.node("property");
    if !member.flag("computed") {
        return name_of(property);
    }
    let property = property.filter(|property| property.is("Literal") && matches!(property.get("value"), Value::Text(..)))?;
    property.text("value").map(|value| value.into_owned())
}

pub fn is_manifest_type(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("TSTypeReference")
            && node.node("typeName").is_some_and(|name| name.is("Identifier") && name.name().is_some_and(|name| MANIFEST_TYPE.is_match(&name)))
    })
}

pub fn is_manifest_name(node: Node) -> bool {
    let name = if node.is("MemberExpression") && !node.flag("computed") { name_of(node.node("property")) } else { name_of(Some(node)) };
    name.is_some_and(|name| MANIFEST_NAME.is_match(&name))
}

fn alternatives(node: Node) -> Option<(Node, Node)> {
    let plain = unwrapped(node);
    let either = plain.is("LogicalExpression") && matches!(plain.text("operator").as_deref(), Some("||" | "??"));
    if either { Some((plain.node("left")?, plain.node("right")?)) } else { None }
}

/// `leavesOf`: the values an expression takes through `||` and `??`, left to right, unwrapped.
pub fn leaves_of(node: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        match alternatives(current) {
            Some((left, right)) => {
                pending.push(right);
                pending.push(left);
            }
            None => found.push(unwrapped(current)),
        }
    }
    found
}

pub fn is_empty_list(node: Node) -> bool {
    node.is("ArrayExpression") && node.list("elements").is_empty()
}
