//! `package-lookups.mts`: calls that look up an installed package or module file, and their inputs.
use crate::typescript::rules::repeated_work::plain;
use crate::typescript::rules::support::view::Node;

fn name_of(node: Option<Node>) -> Option<String> {
    node?.name().map(|name| name.into_owned())
}

const LOOKUP_FUNCTIONS: &[&str] = &["createRequire", "findPackageJSON"];

fn is_import_meta(node: Node) -> bool {
    node.is("MetaProperty")
        && name_of(node.node("meta")).as_deref() == Some("import")
        && name_of(node.node("property")).as_deref() == Some("meta")
}

fn is_require_source(node: Node) -> bool {
    let value = plain(node);
    if value.is("Identifier") {
        return value.name().as_deref() == Some("require");
    }
    is_import_meta(value)
        || (value.is("CallExpression") && name_of(value.node("callee")).as_deref() == Some("createRequire"))
}

fn callee_name(callee: Node) -> Option<String> {
    let value = plain(callee);
    if value.is("MemberExpression") && !value.flag("computed") {
        name_of(value.node("property"))
    } else {
        name_of(Some(value))
    }
}

/// `isPackageLookup`.
pub fn is_package_lookup(call: Node) -> bool {
    let Some(callee) = call.node("callee").map(plain) else { return false };
    let name = callee_name(callee).unwrap_or_default();
    if name == "resolve" {
        return callee.is("MemberExpression") && callee.node("object").is_some_and(is_require_source);
    }
    let resolved_on_result = call.parent().is_some_and(|parent| {
        parent.is("MemberExpression")
            && parent.node("object") == Some(call)
            && name_of(parent.node("property")).as_deref() == Some("resolve")
    });
    LOOKUP_FUNCTIONS.contains(&name.as_str()) && !resolved_on_result
}

/// `lookupInputs`: the arguments, and those of a call that makes the receiver.
pub fn lookup_inputs(call: Node) -> Vec<Node> {
    let mut inputs = call.nodes("arguments");
    let receiver = call
        .node("callee")
        .map(plain)
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("object"))
        .map(plain)
        .filter(|receiver| receiver.is("CallExpression"));
    if let Some(receiver) = receiver {
        inputs.extend(receiver.nodes("arguments"));
    }
    inputs
}
