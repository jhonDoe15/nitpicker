//! `state-writes`: storage, cookie and working-directory state a test file touches, and how a read of it is told apart.
use crate::typescript::rules::escaping::is_valid_regex;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::urls::values::string_value;
use crate::typescript::rules::writes::syntax::js_number;

pub struct StateCall {
    pub key: String,
    pub writes: bool,
}

pub const STORAGE_KEYS: [&str; 2] = ["localStorage", "sessionStorage"];
pub const COOKIE_KEY: &str = "document.cookie";
pub const DIRECTORY_KEY: &str = "process.cwd";

const GLOBAL_HOLDERS: [&str; 4] = ["globalThis", "global", "window", "self"];
const STORAGE_RESTORES: [&str; 2] = ["clear", "removeItem"];
const EMPTY_MATCHERS: [&str; 3] = ["toBeNull", "toBeUndefined", "toBeFalsy"];
const VALUE_MATCHERS: [&str; 4] = ["toBe", "toEqual", "toStrictEqual", "toHaveLength"];
const PAGE_CALLBACKS: [&str; 10] = [
    "evaluate",
    "execute",
    "executeAsync",
    "evaluateHandle",
    "evaluateOnNewDocument",
    "addInitScript",
    "$eval",
    "$$eval",
    "waitForFunction",
    "exposeFunction",
];

/// `String(literal.value)`.
fn literal_text(key: Node) -> Option<String> {
    if let Value::Node(at) = key.get("regex") {
        let regex = key.view.at(at);
        let (pattern, flags) = (regex.text("pattern")?, regex.text("flags")?);
        return Some(if is_valid_regex(&pattern, &flags) {
            format!("/{pattern}/{flags}")
        } else {
            "null".to_string()
        });
    }
    if key.get("bigint") != Value::Null {
        return key.text("bigint").map(|text| text.into_owned());
    }
    match key.get("value") {
        Value::Text(..) => string_value(Some(key)),
        Value::Number(number) => Some(js_number(number)),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => Some("null".to_string()),
    }
}

/// `memberKeyOf`: the property of a member access, written or computed from a literal, else the fallback.
pub fn member_key_of(member: Node, fallback: &str) -> String {
    property_key(member.node("property"), member.flag("computed"), fallback)
}

pub fn property_key(property: Option<Node>, computed: bool, fallback: &str) -> String {
    if !computed && let Some(name) = property.filter(|property| property.is("Identifier")) {
        return name.name().map(|name| name.into_owned()).unwrap_or_default();
    }
    property
        .filter(|property| property.is("Literal"))
        .and_then(literal_text)
        .unwrap_or_else(|| fallback.to_string())
}

pub fn is_unshadowed(scopes: &Scopes, identifier: Node) -> bool {
    let Some(name) = identifier.name() else { return true };
    scopes
        .find_by_name(&name, identifier)
        .is_none_or(|symbol| scopes.defs(symbol).is_empty())
}

fn global_name(scopes: &Scopes, node: Node) -> Option<String> {
    if node.is("Identifier") {
        return is_unshadowed(scopes, node)
            .then(|| node.name().map(|name| name.into_owned()))
            .flatten();
    }
    let object = node
        .node("object")
        .filter(|object| node.is("MemberExpression") && object.is("Identifier"))?;
    let held = GLOBAL_HOLDERS.contains(&object.name()?.as_ref()) && is_unshadowed(scopes, object);
    held.then(|| member_key_of(node, ""))
}

fn called_member(call: Node) -> Option<Node> {
    call.node("callee").filter(|callee| callee.is("MemberExpression"))
}

pub fn state_call(scopes: &Scopes, call: Node) -> Option<StateCall> {
    let member = called_member(call)?;
    let method = member_key_of(member, "");
    let owner = global_name(scopes, member.node("object")?);
    if owner.as_deref() == Some("process") && method == "chdir" {
        return Some(StateCall {
            key: DIRECTORY_KEY.to_string(),
            writes: true,
        });
    }
    let owner = owner.filter(|owner| STORAGE_KEYS.contains(&owner.as_str()))?;
    if method == "setItem" {
        return Some(StateCall {
            key: owner,
            writes: true,
        });
    }
    STORAGE_RESTORES.contains(&method.as_str()).then_some(StateCall {
        key: owner,
        writes: false,
    })
}

pub fn cookie_key(scopes: &Scopes, target: Node) -> Option<String> {
    let is_cookie = target.is("MemberExpression")
        && member_key_of(target, "") == "cookie"
        && target
            .node("object")
            .and_then(|object| global_name(scopes, object))
            .as_deref()
            == Some("document");
    is_cookie.then(|| COOKIE_KEY.to_string())
}

/// `savedValueKey`: the key of what an identifier was initialised from.
pub fn saved_value_key(scopes: &Scopes, value: Node, key_of: &dyn Fn(Node) -> Option<String>) -> Option<String> {
    if !value.is("Identifier") {
        return None;
    }
    let symbol = scopes.find_by_name(&value.name()?, value)?;
    let definition = scopes.defs(symbol).into_iter().next()?;
    let init = definition
        .node
        .node("init")
        .filter(|_| definition.node.is("VariableDeclarator"))?;
    key_of(init)
}

pub fn runs_in_page(node: Node) -> bool {
    node.ancestors().any(|ancestor| is_page_call(Some(ancestor)))
}

pub fn is_page_call(node: Option<Node>) -> bool {
    let Some(node) = node.filter(|node| node.is("CallExpression")) else {
        return false;
    };
    called_member(node).is_some_and(|callee| PAGE_CALLBACKS.contains(&member_key_of(callee, "").as_str()))
}

fn read_target(node: Option<Node>) -> Option<Node> {
    let node = node?;
    if node.is("CallExpression") {
        return called_member(node)?.node("object");
    }
    node.node("object").filter(|_| node.is("MemberExpression"))
}

fn storage_read(scopes: &Scopes, node: Option<Node>) -> Option<String> {
    let owner = global_name(scopes, read_target(node)?)?;
    STORAGE_KEYS.contains(&owner.as_str()).then_some(owner)
}

fn is_empty_match(call: Node, matcher: &str) -> bool {
    if EMPTY_MATCHERS.contains(&matcher) {
        return true;
    }
    let Some(value) = call
        .nodes("arguments")
        .first()
        .copied()
        .filter(|value| value.is("Literal"))
    else {
        return false;
    };
    let empty = value.get("value") == Value::Number(0.0) || value.is_null_value();
    VALUE_MATCHERS.contains(&matcher) && empty
}

/// `assertedEmptyStorage`: the storage an `expect(storage.length).toBe(0)` style assertion says is empty.
pub fn asserted_empty_storage(scopes: &Scopes, call: Node) -> Option<String> {
    let member = called_member(call)?;
    let expectation = member.node("object").filter(|object| object.is("CallExpression"))?;
    let callee = expectation.node("callee").filter(|callee| callee.is("Identifier"))?;
    if callee.name().as_deref() != Some("expect") || !is_empty_match(call, &member_key_of(member, "")) {
        return None;
    }
    storage_read(scopes, expectation.nodes("arguments").first().copied())
}

pub fn is_cypress_spec(scopes: &Scopes) -> bool {
    !scopes.through("cy").is_empty()
}
