//! Which client a call goes through, when the file shows how it was built and that its own retries are on.
use super::File;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::retry_loops::descendants;
use crate::typescript::rules::writes::syntax::{member_name, static_key, unwrapped};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq)]
pub enum ClientKind {
    Aws,
    Model,
}

const MODEL_CLIENTS: [(&str, &[&str]); 2] = [
    ("openai", &["default", "OpenAI", "AzureOpenAI"]),
    ("@anthropic-ai/sdk", &["default", "Anthropic"]),
];
const AWS_PACKAGE: &str = "@aws-sdk/client-";
pub const RETRY_OPTIONS: [&str; 4] = ["maxRetries", "maxAttempts", "retryMode", "retryStrategy"];
const ASSIGNMENTS: [&str; 3] = ["=", "??=", "||="];
const MAX_STEPS: usize = 24;
pub static PICKS_NEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)next|pick|choose|select|random|rotat|fallback").expect("pattern"));

pub fn is_client_module(module: &str) -> bool {
    module.starts_with(AWS_PACKAGE) || MODEL_CLIENTS.iter().any(|(name, _)| *name == module)
}

fn client_kind(file: &File, callee: Node) -> Option<ClientKind> {
    let binding = file.binding(callee)?;
    if MODEL_CLIENTS
        .iter()
        .any(|(module, names)| *module == binding.module && names.contains(&binding.name.as_str()))
    {
        return Some(ClientKind::Model);
    }
    (binding.module.starts_with(AWS_PACKAGE) && binding.name.ends_with("Client")).then_some(ClientKind::Aws)
}

/// Whether an options argument is absent, or an object with only known keys that sets none of `unwanted`.
pub fn leaves_out(options: Option<Node>, unwanted: &[&str]) -> bool {
    let Some(options) = options else { return true };
    let known = |property: Node| static_key(property).is_some_and(|key| !unwanted.contains(&key.as_str()));
    options.is("ObjectExpression") && options.nodes("properties").into_iter().all(known)
}

pub fn is_empty_value(node: Node) -> bool {
    (node.is("Literal") && node.is_null_value())
        || (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
}

fn is_set(value: &Option<Node>) -> bool {
    !value.is_some_and(is_empty_value)
}

fn only_value(values: Vec<Option<Node>>) -> Option<Node> {
    let built: Vec<_> = values.into_iter().filter(is_set).collect();
    if let [only] = built.as_slice() { *only } else { None }
}

fn assigned_value<'v>(target: Node<'v>) -> Option<Node<'v>> {
    let parent = target.parent()?;
    if parent.is("VariableDeclarator") && parent.node("id") == Some(target) {
        return parent.node("init");
    }
    let assigned = is_written(target) && ASSIGNMENTS.contains(&parent.text("operator").as_deref().unwrap_or_default());
    if assigned { parent.node("right") } else { None }
}

fn variable_value<'v>(file: &File<'_, '_, 'v>, name: Node<'v>) -> Option<Node<'v>> {
    let variable = file.scopes.find_by_name(&name.name()?, name)?;
    if file
        .scopes
        .defs(variable)
        .iter()
        .any(|definition| definition.kind != DefKind::Variable)
    {
        return None;
    }
    let references = file.scopes.references(variable).into_iter();
    only_value(
        references
            .filter(|reference| reference.write)
            .map(|reference| assigned_value(reference.identifier))
            .collect(),
    )
}

pub fn is_own_field(node: Node, name: &str) -> bool {
    node.is("MemberExpression")
        && node.node("object").is_some_and(|object| object.is("ThisExpression"))
        && member_name(node).as_deref() == Some(name)
}

fn is_written(node: Node) -> bool {
    node.parent()
        .is_some_and(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(node))
}

fn written_field<'v>(node: Node<'v>, name: &str) -> Option<Option<Node<'v>>> {
    if node.is("TSParameterProperty") {
        let parameter = node.node("parameter").filter(|parameter| parameter.is("Identifier"));
        return parameter
            .filter(|parameter| parameter.name().as_deref() == Some(name))
            .map(|_| None);
    }
    if node.is("PropertyDefinition") && static_key(node).as_deref() == Some(name) {
        return if node.get("value") == Value::Null {
            None
        } else {
            Some(node.node("value"))
        };
    }
    (is_own_field(node, name) && is_written(node)).then(|| assigned_value(node))
}

fn field_value<'v>(field: Node<'v>) -> Option<Node<'v>> {
    let owner = field.ancestors().find(|node| node.is("ClassBody"))?;
    let name = member_name(field)?;
    only_value(
        owner
            .descendants()
            .into_iter()
            .filter_map(|node| written_field(node, &name))
            .collect(),
    )
}

/// `resolveFunction`: the function a name stands for, when the file declares it once.
pub fn resolve_function<'v>(file: &File<'_, '_, 'v>, name: Node<'v>) -> Option<Node<'v>> {
    let text = name.is("Identifier").then(|| name.name()).flatten()?;
    let definitions = file.scopes.defs(file.scopes.find_by_name(&text, name)?);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    if definition.kind == DefKind::FunctionName {
        return Some(definition.node);
    }
    let declaration = definition.node.parent()?;
    let constant = definition.kind == DefKind::Variable && declaration.text("kind").as_deref() == Some("const");
    definition
        .node
        .node("init")
        .filter(|init| constant && is_function(*init))
}

fn returned_values(function: Node) -> Vec<Option<Node>> {
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![Some(body)];
    }
    descendants(body)
        .into_iter()
        .filter(|node| node.is("ReturnStatement"))
        .map(|node| node.node("argument"))
        .collect()
}

fn possible_values<'v>(file: &File<'_, '_, 'v>, node: Node<'v>) -> Vec<Option<Node<'v>>> {
    match node.kind() {
        "Identifier" => vec![variable_value(file, node)],
        "MemberExpression" if node.node("object").is_some_and(|object| object.is("ThisExpression")) => {
            vec![field_value(node)]
        }
        "LogicalExpression" => vec![node.node("left"), node.node("right")],
        "CallExpression" => {
            let called = node
                .node("callee")
                .and_then(|callee| resolve_function(file, unwrapped(callee)));
            called
                .filter(|called| is_function(*called))
                .map(returned_values)
                .unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

pub fn called_name(call: Node) -> String {
    let Some(called) = call.node("callee").map(unwrapped) else {
        return String::new();
    };
    if called.is("MemberExpression") {
        return member_name(called).unwrap_or_default();
    }
    called
        .name()
        .filter(|_| called.is("Identifier"))
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

fn is_rebuilt_alike(options: Option<Node>) -> bool {
    let nodes = options.map(|options| options.descendants()).unwrap_or_default();
    !nodes
        .into_iter()
        .any(|node| node.is("CallExpression") && PICKS_NEXT.is_match(&called_name(node)))
}

/// The bodies of a class's methods and accessors with one name.
pub fn own_methods<'v>(owner: Node<'v>, name: &str) -> Vec<Node<'v>> {
    let named = |member: &Node| {
        let key = member
            .node("key")
            .filter(|key| member.is("MethodDefinition") && key.is("Identifier"));
        key.and_then(|key| key.name()).as_deref() == Some(name)
    };
    let methods = owner.nodes("body").into_iter().filter(named);
    methods
        .filter_map(|member| member.node("value")?.node("body"))
        .collect()
}

pub fn method_of<'v>(call: Node<'v>) -> Vec<Node<'v>> {
    let owner = call.ancestors().find(|node| node.is("ClassBody"));
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
    let own = callee.filter(|callee| callee.node("object").is_some_and(|object| object.is("ThisExpression")));
    owner
        .zip(own.and_then(member_name))
        .map(|(owner, name)| own_methods(owner, &name))
        .unwrap_or_default()
}

type Known = HashMap<u32, Option<ClientKind>>;

fn found_kind<'v>(file: &File<'_, '_, 'v>, node: Node<'v>, known: &mut Known) -> Option<ClientKind> {
    if node.is("NewExpression") {
        let options = node.nodes("arguments").first().copied();
        let default = leaves_out(options, &RETRY_OPTIONS) && is_rebuilt_alike(options);
        return if default {
            client_kind(file, node.node("callee")?)
        } else {
            None
        };
    }
    let values = possible_values(file, node).into_iter().filter(is_set);
    let kinds: Vec<_> = values.map(|value| kind_of(file, value, known)).collect();
    let first = kinds.first().copied().flatten()?;
    kinds.iter().all(|kind| *kind == Some(first)).then_some(first)
}

fn kind_of<'v>(file: &File<'_, '_, 'v>, value: Option<Node<'v>>, known: &mut Known) -> Option<ClientKind> {
    let node = unwrapped(value?);
    if let Some(kind) = known.get(&node.index) {
        return *kind;
    }
    if known.len() > MAX_STEPS {
        return None;
    }
    known.insert(node.index, None);
    let kind = found_kind(file, node, known);
    known.insert(node.index, kind);
    kind
}

pub fn retrying_client<'v>(file: &File<'_, '_, 'v>, value: Option<Node<'v>>) -> Option<ClientKind> {
    kind_of(file, value, &mut Known::new())
}
