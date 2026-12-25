//! `isInvariant`: an expression built only of plain parts whose every name keeps its value through the loop,
//! neither declared, assigned nor mutated by a method there.
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const DELETE: &str = "delete";
pub const MUTATING_METHODS: [&str; 14] = [
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
    "set",
    "add",
    DELETE,
    "clear",
    "assign",
];
pub const PLAIN_KINDS: [&str; 14] = [
    "Identifier",
    "Literal",
    "ThisExpression",
    "MemberExpression",
    "ObjectExpression",
    "ArrayExpression",
    "Property",
    "TemplateLiteral",
    "TemplateElement",
    "UnaryExpression",
    "BinaryExpression",
    "LogicalExpression",
    "TSNonNullExpression",
    "TSAsExpression",
];
static LOGGING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)log").expect("pattern"));

/// The repeated region: the loop's extent, its body, the call it repeats, and a name left out of the check.
#[derive(Clone)]
pub struct Repeated<'v> {
    pub range: (u32, u32),
    pub body: Node<'v>,
    pub target: Node<'v>,
    pub except: Option<String>,
}

fn is_plain_link(node: Node) -> bool {
    node.is("MemberExpression")
        && !node.flag("computed")
        && !node.flag("optional")
        && node.node("property").is_some_and(|property| property.is("Identifier"))
}

/// `plainChainRoot`: the root of a member chain of plain links.
pub fn plain_chain_root(node: Node) -> Option<Node> {
    let mut links = vec![node];
    while let Some(object) = links
        .last()
        .filter(|link| link.is("MemberExpression"))
        .and_then(|link| link.node("object"))
    {
        links.push(object);
    }
    let root = links.pop()?;
    links.into_iter().all(is_plain_link).then_some(root)
}

fn inner_of(node: Node) -> Option<Node> {
    match node.kind() {
        "MemberExpression" => node.node("object"),
        "CallExpression" => node.node("callee"),
        "TSNonNullExpression" | "TSAsExpression" | "ChainExpression" => node.node("expression"),
        _ => None,
    }
}

fn root_name(node: Node) -> Option<String> {
    let mut root = node;
    while let Some(next) = inner_of(root) {
        root = next;
    }
    if root.is("ThisExpression") {
        return Some("this".into());
    }
    root.is("Identifier")
        .then(|| root.name().map(|name| name.into_owned()))
        .flatten()
}

fn member_names(node: Node) -> Vec<String> {
    let mut names = Vec::new();
    let mut current = Some(node);
    while let Some(member) = current.filter(|member| member.is("MemberExpression")) {
        let property = member.node("property").filter(|property| property.is("Identifier"));
        names.push(
            property
                .and_then(|property| property.name())
                .map(|name| name.into_owned())
                .unwrap_or_default(),
        );
        current = member.node("object");
    }
    names
}

fn call_mutation(node: Node) -> Option<String> {
    let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    if root_name(callee).as_deref() == Some("this") {
        return (!LOGGING.is_match(&member_names(callee).join("."))).then(|| "this".to_string());
    }
    let method = member_names(callee).into_iter().next().unwrap_or_default();
    if MUTATING_METHODS.contains(&method.as_str()) {
        root_name(callee.node("object")?)
    } else {
        None
    }
}

fn target_of(node: Node) -> Option<Node> {
    match node.kind() {
        "AssignmentExpression" => node.node("left"),
        "UpdateExpression" => node.node("argument"),
        "UnaryExpression" if node.text("operator").as_deref() == Some(DELETE) => node.node("argument"),
        _ => None,
    }
}

fn mutation_root(node: Node) -> Option<String> {
    if node.is("CallExpression") {
        return call_mutation(node);
    }
    target_of(node)
        .filter(|target| target.is("MemberExpression"))
        .and_then(root_name)
}

fn mutated_roots(repeated: &Repeated) -> HashSet<String> {
    repeated
        .body
        .descendants()
        .into_iter()
        .filter(|node| !repeated.target.contains(*node))
        .filter_map(mutation_root)
        .collect()
}

/// `isReference`: not a property name of a member, nor the key of a plain property.
pub fn is_reference(node: Node) -> bool {
    let Some(parent) = node.parent() else { return true };
    if parent.is("MemberExpression") {
        return parent.node("object") == Some(node) || parent.flag("computed");
    }
    !(parent.is("Property")
        && parent.node("key") == Some(node)
        && !parent.flag("computed")
        && !parent.flag("shorthand"))
}

fn within(range: (u32, u32), node: Node) -> bool {
    range.0 <= node.start() && node.end() <= range.1
}

fn is_stable(scopes: &Scopes, node: Node, range: (u32, u32)) -> bool {
    let Some(name) = node.name() else { return true };
    let Some(variable) = scopes.find_by_name(&name, node) else {
        return true;
    };
    let declared_inside = scopes
        .defs(variable)
        .iter()
        .any(|definition| within(range, definition.name));
    let written_inside = scopes
        .references(variable)
        .iter()
        .any(|reference| reference.write && within(range, reference.identifier));
    !(declared_inside || written_inside)
}

pub fn is_plain_node(node: Node) -> bool {
    if !PLAIN_KINDS.contains(&node.kind()) {
        return false;
    }
    if node.is("UnaryExpression") {
        return node.text("operator").as_deref() != Some(DELETE);
    }
    !node.is("Property")
        || (!node.flag("computed") && node.text("kind").as_deref() == Some("init") && !node.flag("method"))
}

/// `isInvariant`.
pub fn is_invariant(scopes: &Scopes, node: Node, repeated: &Repeated) -> bool {
    let nodes = node.descendants();
    if !nodes.iter().all(|each| is_plain_node(*each)) {
        return false;
    }
    let mutated = mutated_roots(repeated);
    nodes.iter().all(|each| {
        if each.is("ThisExpression") {
            return !mutated.contains("this");
        }
        let Some(name) = each.name().filter(|_| each.is("Identifier") && is_reference(*each)) else {
            return true;
        };
        if repeated.except.as_deref() == Some(name.as_ref()) {
            return true;
        }
        is_stable(scopes, *each, repeated.range) && !mutated.contains(name.as_ref())
    })
}

/// `mentions`: a reference to the name somewhere in the node.
pub fn mentions(node: Node, name: &str) -> bool {
    node.descendants()
        .into_iter()
        .any(|each| each.is("Identifier") && each.name().as_deref() == Some(name) && is_reference(each))
}
