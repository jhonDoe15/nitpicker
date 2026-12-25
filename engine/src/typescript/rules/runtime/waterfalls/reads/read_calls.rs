//! `read-calls.mts`: the `const x = await read(...)` statements of a block, and the checks that keep one out of a run.
use super::super::super::walk::name_of;
use super::project_reads::calls_read_only_function;
use crate::typescript::rules::orm_sites::{OrmKind, call_chain, orm_site};
use crate::typescript::rules::react::effects::declared_variables;
use crate::typescript::rules::secrets::words::words_of;
use crate::typescript::rules::security_values::{defs, string_value};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::transactions::clients::root_node;
use crate::typescript::rules::urls::values::source;
use regex::Regex;
use std::sync::LazyLock;

const GUARD_WORDS: [&str; 21] = [
    "auth",
    "authorization",
    "authorize",
    "permission",
    "permissions",
    "session",
    "membership",
    "memberships",
    "role",
    "roles",
    "access",
    "owner",
    "ownership",
    "allowed",
    "policy",
    "credential",
    "credentials",
    "token",
    "verify",
    "guard",
    "acl",
];
const LOCKING_STEPS: [&str; 6] = ["for", "forUpdate", "forShare", "forNoKeyUpdate", "lock", "setLock"];

static TRANSACTION_CLIENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:tx|trx|txn|t|manager|em|runner|queryRunner|entityManager)$|transaction").expect("pattern")
});

/// What a rule run needs to ask about reads: the scopes, the text of the file and the ORMs it knows.
pub struct Env<'c, 'a, 'v> {
    pub scopes: &'c Scopes<'a, 'v>,
    pub text: &'c str,
    pub path: &'c str,
    pub orms: &'c [String],
}

#[derive(Clone, Copy)]
pub struct ReadStatement<'v> {
    pub statement: Node<'v>,
    pub call: Node<'v>,
    pub id: Node<'v>,
}

fn plain_properties(options: Node) -> Option<Vec<(String, Node)>> {
    let mut found: Vec<(String, Node)> = Vec::new();
    for property in options.nodes("properties") {
        let name = if property.is("Property") {
            name_of(property.node("key"))
        } else {
            None
        };
        let (true, false, Some(name)) = (property.is("Property"), property.flag("computed"), name) else {
            return None;
        };
        found.retain(|(known, _)| *known != name);
        found.push((name, property));
    }
    Some(found)
}

fn reads_with_options(options: Option<Node>) -> bool {
    let Some(options) = options else { return true };
    if !options.is("ObjectExpression") {
        return false;
    }
    let Some(properties) = plain_properties(options) else {
        return false;
    };
    if properties.iter().any(|(name, _)| name == "body") {
        return false;
    }
    let verb = match properties.iter().find(|(name, _)| name == "method") {
        None => Some("GET".to_string()),
        Some((_, method)) => string_value(method.node("value")).map(|text| text.to_uppercase()),
    };
    verb.is_some_and(|verb| verb == "GET" || verb == "HEAD")
}

fn is_read_fetch(call: Node) -> bool {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("fetch"));
    let arguments = call.nodes("arguments");
    callee.is_some() && !arguments.is_empty() && arguments.len() <= 2 && reads_with_options(arguments.get(1).copied())
}

/// `isReadCall`.
pub fn is_read_call(call: Node, orms: &[String]) -> bool {
    is_read_fetch(call) || orm_site(call, OrmKind::Read, orms).is_some()
}

fn awaited_read(statement: Node) -> Option<(Node, Node)> {
    let declarations = statement.nodes("declarations");
    let [declarator] = declarations.as_slice() else {
        return None;
    };
    let awaited = declarator.node("init").filter(|init| init.is("AwaitExpression"))?;
    let call = awaited
        .node("argument")
        .filter(|argument| argument.is("CallExpression"))?;
    Some((call, declarator.node("id")?))
}

/// `readStatement`.
pub fn read_statement<'v>(statement: Node<'v>, env: &Env<'_, '_, 'v>) -> Option<ReadStatement<'v>> {
    if !statement.is("VariableDeclaration") || statement.text("kind").as_deref() != Some("const") {
        return None;
    }
    let (call, id) = awaited_read(statement)?;
    let reads = is_read_call(call, env.orms) || calls_read_only_function(call, env);
    reads.then_some(ReadStatement { statement, call, id })
}

fn declared_init<'v>(root: Node<'v>, scopes: &Scopes<'_, 'v>) -> Option<Node<'v>> {
    let definitions = defs(scopes, root);
    let definition = definitions
        .first()
        .filter(|definition| definition.kind == DefKind::Variable && definition.node.is("VariableDeclarator"))?;
    definition.node.node("init")
}

fn client_names(call: Node, scopes: &Scopes) -> Vec<String> {
    let root = root_node(call);
    let Some(name) = root.is("Identifier").then(|| name_of(Some(root))).flatten() else {
        return Vec::new();
    };
    let source = declared_init(root, scopes).map(root_node);
    let mut names = vec![name];
    names.extend(
        source
            .filter(|source| source.is("Identifier"))
            .and_then(|source| name_of(Some(source))),
    );
    names
}

fn step_names(call: Node) -> Vec<String> {
    call_chain(call)
        .steps
        .into_iter()
        .map(|step| step.name.unwrap_or_default())
        .collect()
}

/// `runsInTransaction`.
pub fn runs_in_transaction(read: &ReadStatement, scopes: &Scopes) -> bool {
    step_names(read.call)
        .iter()
        .any(|name| LOCKING_STEPS.contains(&name.as_str()))
        || client_names(read.call, scopes)
            .iter()
            .any(|name| TRANSACTION_CLIENT.is_match(name))
}

/// `looksLikeGuard`.
pub fn looks_like_guard(read: &ReadStatement, text: &str) -> bool {
    let mut names = step_names(read.call);
    names.push(source(text, read.id).to_string());
    names
        .iter()
        .any(|name| words_of(name).iter().any(|word| GUARD_WORDS.contains(&word.as_str())))
}

/// `readsEarlier`: the later call mentions a name an earlier read declared.
pub fn reads_earlier(later: &ReadStatement, earlier: &[ReadStatement], scopes: &Scopes) -> bool {
    let (start, end) = (later.call.start(), later.call.end());
    earlier.iter().any(|read| {
        let declarators = read.statement.nodes("declarations");
        declarators
            .into_iter()
            .flat_map(|declarator| declared_variables(scopes, declarator))
            .any(|variable| {
                scopes
                    .references_with_types(variable)
                    .iter()
                    .any(|reference| reference.identifier.start() >= start && reference.identifier.end() <= end)
            })
    })
}
