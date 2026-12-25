//! The calls that send a request through such a client: `create`, `parse` or `generate` under a model client, and
//! `send(new SomeCommand(...))` on an AWS one.
use super::File;
use super::built_clients::{ClientKind, leaves_out, retrying_client};
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::writes::syntax::{member_name, unwrapped};

const MODEL_REQUESTS: [&str; 3] = ["create", "parse", "generate"];
const PLAIN_COMMANDS: [&str; 5] = [
    "ConverseCommand",
    "InvokeModelCommand",
    "PublishCommand",
    "SendEmailCommand",
    "SendMessageCommand",
];

pub struct ClientRequest {
    pub kind: ClientKind,
    name: String,
}

impl ClientRequest {
    /// Whether a failure of the call alone comes from the service: `parse` also fails on an answer it cannot read, and
    /// many AWS commands fail until something else is ready.
    pub fn fails_only_in_service(&self) -> bool {
        match self.kind {
            ClientKind::Model => self.name != "parse",
            ClientKind::Aws => PLAIN_COMMANDS.contains(&self.name.as_str()),
        }
    }
}

fn is_command(name: &str) -> bool {
    let word = |character: char| character.is_ascii_alphanumeric() || character == '_';
    name.strip_suffix("Command")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(word))
}

fn command_name<'v>(file: &File<'_, '_, 'v>, argument: Node<'v>) -> Option<String> {
    let built = resolve_constant(file.scopes, argument);
    let callee = built
        .node("callee")
        .filter(|callee| built.is("NewExpression") && callee.is("Identifier"))?;
    callee
        .name()
        .map(|name| name.into_owned())
        .filter(|name| is_command(name))
}

fn namespace_root<'v>(member: Node<'v>) -> Option<Node<'v>> {
    let mut node = unwrapped(member.node("object")?);
    while node.is("MemberExpression") {
        let object = unwrapped(node.node("object")?);
        if object.is("ThisExpression") {
            break;
        }
        node = object;
    }
    Some(node)
}

pub fn client_request<'v>(file: &File<'_, '_, 'v>, call: Node<'v>) -> Option<ClientRequest> {
    let callee = unwrapped(call.node("callee")?);
    let name = callee.is("MemberExpression").then(|| member_name(callee)).flatten()?;
    let arguments = call.nodes("arguments");
    if arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return None;
    }
    if MODEL_REQUESTS.contains(&name.as_str()) && leaves_out(arguments.get(1).copied(), &["maxRetries"]) {
        let kind = retrying_client(file, namespace_root(callee)).filter(|kind| *kind == ClientKind::Model)?;
        return Some(ClientRequest { kind, name });
    }
    let command = command_name(file, *arguments.first().filter(|_| name == "send")?)?;
    let kind = retrying_client(file, callee.node("object")).filter(|kind| *kind == ClientKind::Aws)?;
    Some(ClientRequest { kind, name: command })
}
