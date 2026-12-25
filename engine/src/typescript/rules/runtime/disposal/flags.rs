//! The flags a class sets when it is torn down. Ported from `disposal-flags.mts`.
use crate::typescript::rules::runtime::walk::{name_of, without_nested};
use crate::typescript::rules::support::view::Node;

const TEARDOWN_METHODS: &[&str] = &["dispose", "close", "destroy", "ngOnDestroy"];
const GUARD_NAMES: &[&str] = &["dispos", "destroy", "closed", "isclos", "cancel", "abort", "unmount"];
const FLAG_STEMS: &[&str] = &["dispos", "clos", "destroy"];
const FUNCTIONS: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

/// A name folded the way a case-insensitive unicode regular expression compares it.
fn folded(name: &str) -> String {
    name.chars()
        .flat_map(|character| {
            if character == '\u{17f}' {
                's'.to_lowercase()
            } else {
                character.to_lowercase()
            }
        })
        .collect()
}

/// `GUARD_NAME`.
pub fn is_guard_name(name: &str) -> bool {
    let name = folded(name);
    GUARD_NAMES.iter().any(|guard| name.contains(guard))
}

/// `FLAG_NAME`: `/^_?(?:is)?(?:dispos|clos|destroy)(?:ed)?$/iu`.
fn is_flag_name(name: &str) -> bool {
    let name = folded(name);
    let name = name.strip_prefix('_').unwrap_or(&name);
    [name.strip_prefix("is"), Some(name)].into_iter().flatten().any(|rest| {
        FLAG_STEMS.iter().any(|stem| {
            rest.strip_prefix(stem)
                .is_some_and(|tail| tail.is_empty() || tail == "ed")
        })
    })
}

/// `keyName`: the name of an identifier or private identifier.
pub fn key_name(node: Node) -> Option<String> {
    if matches!(node.kind(), "Identifier" | "PrivateIdentifier") {
        name_of(Some(node))
    } else {
        None
    }
}

/// `methodName`: the name of a method or field that is not computed.
pub fn method_name(member: Node) -> Option<String> {
    if !matches!(member.kind(), "MethodDefinition" | "PropertyDefinition") || member.flag("computed") {
        return None;
    }
    key_name(member.node("key")?)
}

/// `nodesOf`: the nodes of a function without the functions nested in it.
pub fn nodes_of(root: Node) -> Vec<Node> {
    without_nested(root, FUNCTIONS)
}

fn flag_assigned_true(node: Node) -> Option<String> {
    if !node.is("AssignmentExpression") || node.text("operator").as_deref() != Some("=") {
        return None;
    }
    node.node("right")
        .filter(|right| right.is("Literal") && right.flag("value"))?;
    let left = node
        .node("left")
        .filter(|left| left.is("MemberExpression") && !left.flag("computed"))?;
    left.node("object").filter(|object| object.is("ThisExpression"))?;
    key_name(left.node("property")?).filter(|name| is_flag_name(name))
}

/// `flagsSetByTeardown`: the flags a teardown method sets to `true`, in the order they are found.
pub fn flags_set_by_teardown(body: &[Node]) -> Vec<String> {
    let mut flags: Vec<String> = Vec::new();
    for member in body {
        let teardown = matches!(member.kind(), "MethodDefinition" | "PropertyDefinition")
            && method_name(*member).is_some_and(|name| TEARDOWN_METHODS.contains(&name.as_str()));
        let Some(value) = member.node("value").filter(|_| teardown) else {
            continue;
        };
        for node in nodes_of(value) {
            if let Some(flag) = flag_assigned_true(node)
                && !flags.contains(&flag)
            {
                flags.push(flag);
            }
        }
    }
    flags
}
