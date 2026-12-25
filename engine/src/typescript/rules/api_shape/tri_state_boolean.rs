//! `no-tri-state-boolean`: a parameter, member or return value typed as a boolean that may also be `undefined` or
//! `null`, or an optional boolean outside a props type. With the `jsdoc` option, the same types in JSDoc tags.
use super::identifier_start;
use crate::typescript::rules::Context;
use crate::typescript::rules::comments::jsdoc::{self, Tag};
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::urls::values::SPACE;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-tri-state-boolean";
const FUNCTIONS: [&str; 7] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
    "TSFunctionType",
    "TSMethodSignature",
];
const MEMBER_TAGS: [&str; 3] = ["param", "property", "prop"];
const OTHER_TYPE_TAGS: [&str; 6] = ["returns", "return", "type", "typedef", "satisfies", "this"];

static TRI_STATE_TYPE: LazyLock<Regex> = LazyLock::new(|| {
    let forms = [
        format!(r"\?{SPACE}*boolean"),
        format!(r"boolean{SPACE}*\|{SPACE}*(?:undefined|null)"),
        format!(r"(?:undefined|null){SPACE}*\|{SPACE}*boolean"),
        "boolean=".to_string(),
    ];
    Regex::new(&format!(r"^(?:Promise<{SPACE}*)?(?:{}){SPACE}*>?$", forms.join("|"))).expect("pattern")
});
static BARE_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[[0-9A-Za-z_$]+\]$").expect("pattern"));

/// `isTriStateTag` and `triStateBooleanTags` of the JavaScript preset.
pub fn is_tri_state_tag(tag: &Tag) -> bool {
    let Some(kind) = &tag.kind else { return false };
    if !MEMBER_TAGS.contains(&tag.tag.as_str()) && !OTHER_TYPE_TAGS.contains(&tag.tag.as_str()) {
        return false;
    }
    let optional_parameter = tag.tag == "param" && BARE_NAME.is_match(tag.name.as_deref().unwrap_or(""));
    TRI_STATE_TYPE.is_match(kind) || (optional_parameter && kind == "boolean")
}

fn is_absent(node: Node) -> bool {
    node.is("TSUndefinedKeyword") || node.is("TSNullKeyword")
}

fn literal_bool(node: Node) -> Option<bool> {
    let literal = node
        .node("literal")
        .filter(|_| node.is("TSLiteralType"))
        .filter(|literal| literal.is("Literal"))?;
    match literal.get("value") {
        Value::Bool(value) => Some(value),
        _ => None,
    }
}

fn is_boolean_members(members: &[Node]) -> bool {
    if members.len() == 1 {
        return members[0].is("TSBooleanKeyword");
    }
    let values: Vec<Option<bool>> = members.iter().map(|member| literal_bool(*member)).collect();
    members.len() == 2 && values.contains(&Some(true)) && values.contains(&Some(false))
}

fn is_tri_state_union(node: Node) -> bool {
    if !node.is("TSUnionType") {
        return false;
    }
    let types: Vec<Node> = node.nodes("types").into_iter().map(unparenthesized_type).collect();
    let present: Vec<Node> = types.iter().copied().filter(|member| !is_absent(*member)).collect();
    present.len() < types.len() && is_boolean_members(&present)
}

fn resolved_type(node: Node) -> Node {
    let is_promise =
        node.is("TSTypeReference") && node.node("typeName").and_then(|name| name.name()).as_deref() == Some("Promise");
    let arguments = node
        .node("typeArguments")
        .map(|arguments| arguments.nodes("params"))
        .unwrap_or_default();
    if is_promise && arguments.len() == 1 {
        unparenthesized_type(arguments[0])
    } else {
        node
    }
}

fn is_tri_state(annotation: Option<Node>) -> bool {
    annotation
        .and_then(|annotation| annotation.node("typeAnnotation"))
        .is_some_and(|kind| is_tri_state_union(resolved_type(unparenthesized_type(kind))))
}

fn annotated_type(node: Node) -> Option<Node> {
    node.node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"))
        .map(unparenthesized_type)
}

fn is_props_type(node: Node) -> bool {
    let owner = node
        .ancestors()
        .find(|ancestor| ancestor.is("TSTypeAliasDeclaration") || ancestor.is("TSInterfaceDeclaration"));
    owner
        .and_then(|owner| owner.node("id"))
        .and_then(|id| id.name())
        .is_some_and(|name| name.ends_with("Props"))
}

fn is_override(owner: Option<Node>) -> bool {
    owner.is_some_and(|owner| {
        owner.is("MethodDefinition") && owner.flag("override") && owner.text("kind").as_deref() != Some("constructor")
    })
}

fn bare_parameter(mut parameter: Node) -> Node {
    loop {
        let inner = match parameter.kind() {
            "AssignmentPattern" => parameter.node("left"),
            "TSParameterProperty" => parameter.node("parameter"),
            "RestElement" => parameter.node("argument"),
            _ => return parameter,
        };
        match inner {
            Some(inner) => parameter = inner,
            None => return parameter,
        }
    }
}

fn message(name: &str) -> String {
    format!(
        "{name} is a boolean that can also be absent, so it has three states: true, false and nothing. Take a required `boolean`, or name each state in a union of string literals (`'on' | 'off' | 'auto'`)."
    )
}

fn function_reports(node: Node, text: &str, found: &mut Vec<(u32, u32, String)>) {
    if is_override(node.parent()) {
        return;
    }
    for parameter in node.nodes("params") {
        let bare = bare_parameter(parameter);
        if !bare.is("Identifier") {
            continue;
        }
        let optional_boolean =
            bare.flag("optional") && annotated_type(bare).is_some_and(|kind| kind.is("TSBooleanKeyword"));
        if is_tri_state(bare.node("typeAnnotation")) || optional_boolean {
            found.push((
                identifier_start(bare, text),
                bare.end(),
                message(&format!("`{}`", bare.name().unwrap_or_default())),
            ));
        }
    }
    if let Some(returned) = node.node("returnType").filter(|returned| is_tri_state(Some(*returned))) {
        found.push((returned.start(), returned.end(), message("The return value")));
    }
}

fn member_reports(node: Node, found: &mut Vec<(u32, u32, String)>) {
    let optional_boolean = node.flag("optional")
        && annotated_type(node).is_some_and(|kind| kind.is("TSBooleanKeyword"))
        && !is_props_type(node);
    if is_tri_state(node.node("typeAnnotation")) || optional_boolean {
        let name = node
            .node("key")
            .and_then(|key| key.name())
            .map_or_else(|| "this member".to_string(), |name| name.into_owned());
        found.push((node.start(), node.end(), message(&format!("`{name}`"))));
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes() {
        if FUNCTIONS.contains(&node.kind()) {
            function_reports(node, context.file.text, &mut found);
        } else if node.is("TSPropertySignature") || node.is("PropertyDefinition") {
            member_reports(node, &mut found);
        }
    }
    if context.setting(&format!("{RULE}.jsdoc")) == Some("true") {
        for (start, end) in jsdoc::tagged_blocks(context.file, is_tri_state_tag) {
            found.push((start, end, message("This JSDoc type")));
        }
    }
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
