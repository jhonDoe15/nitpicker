//! `write-keys`: the state key a write targets (`process.env`, a global, an overridden built-in) and its message.
use super::state_writes::{COOKIE_KEY, DIRECTORY_KEY, STORAGE_KEYS, cookie_key, is_unshadowed, property_key};
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

/// A member access, or the one `writingCallKey` builds for a call that writes `target[name]`.
#[derive(Clone, Copy)]
pub struct Member<'v> {
    object: Node<'v>,
    property: Node<'v>,
    computed: bool,
}

const GLOBAL_OBJECTS: [&str; 4] = ["globalThis", "global", "window", "self"];
const OVERRIDDEN_OBJECTS: [&str; 5] = ["Date", "Math", "Intl", "console", "navigator"];
const COMPUTED_KEY: &str = "[computed]";
pub const ENV_KEY: &str = "process.env";
const WRITING_CALLS: [&str; 5] = [
    "Object.assign",
    "Object.defineProperty",
    "Reflect.set",
    "Reflect.deleteProperty",
    "Reflect.defineProperty",
];
const FILE_SETUP_CALLS: [&str; 7] = [
    "beforeAll",
    "beforeEach",
    "vi.hoisted",
    "vi.mock",
    "vi.doMock",
    "jest.mock",
    "jest.doMock",
];

pub fn member_of(node: Node) -> Option<Member> {
    if !node.is("MemberExpression") {
        return None;
    }
    Some(Member {
        object: node.node("object")?,
        property: node.node("property")?,
        computed: node.flag("computed"),
    })
}

fn key_of(member: Member, fallback: &str) -> String {
    property_key(Some(member.property), member.computed, fallback)
}

fn is_process_env(member: Member) -> bool {
    !member.computed
        && member.object.is("Identifier")
        && member.object.name().as_deref() == Some("process")
        && member.property.is("Identifier")
        && member.property.name().as_deref() == Some("env")
}

pub fn target_key(scopes: &Scopes, target: Option<Member>) -> Option<String> {
    let target = target?;
    if is_process_env(target) {
        return is_unshadowed(scopes, target.object).then(|| ENV_KEY.to_string());
    }
    if let Some(inner) = member_of(target.object).filter(|inner| is_process_env(*inner)) {
        return is_unshadowed(scopes, inner.object).then(|| ENV_KEY.to_string());
    }
    let object = target.object;
    if !object.is("Identifier") || !is_unshadowed(scopes, object) {
        return None;
    }
    let name = object.name()?;
    if GLOBAL_OBJECTS.contains(&name.as_ref()) {
        return Some(format!("globalThis.{}", key_of(target, COMPUTED_KEY)));
    }
    OVERRIDDEN_OBJECTS
        .contains(&name.as_ref())
        .then(|| format!("{name}.{}", key_of(target, COMPUTED_KEY)))
}

fn callee_name(callee: Node) -> String {
    let object = callee.node("object").filter(|object| object.is("Identifier"));
    let property = callee.node("property").filter(|property| property.is("Identifier"));
    match (
        callee.is("MemberExpression") && !callee.flag("computed"),
        object,
        property,
    ) {
        (true, Some(object), Some(property)) => format!("{}.{}", name_of(object), name_of(property)),
        _ => String::new(),
    }
}

fn name_of(node: Node) -> String {
    node.name().map_or_default(Cow::into_owned)
}

fn writing_call_key(scopes: &Scopes, call: Node) -> Option<String> {
    let arguments = call.nodes("arguments");
    let (target, name) = (arguments.first().copied()?, arguments.get(1).copied());
    let callee = callee_name(call.node("callee")?);
    if !WRITING_CALLS.contains(&callee.as_str()) {
        return None;
    }
    if let Some(env) = member_of(target).filter(|env| is_process_env(*env)) {
        return is_unshadowed(scopes, env.object).then(|| ENV_KEY.to_string());
    }
    let name = name.filter(|name| name.is("Literal") && callee != "Object.assign")?;
    target_key(
        scopes,
        Some(Member {
            object: target,
            property: name,
            computed: true,
        }),
    )
}

pub fn direct_write_key(scopes: &Scopes, node: Node) -> Option<String> {
    match node.kind() {
        "AssignmentExpression" => {
            let left = node.node("left")?;
            target_key(scopes, member_of(left)).or_else(|| cookie_key(scopes, left))
        }
        "UnaryExpression" if node.text("operator").as_deref() == Some("delete") => {
            target_key(scopes, member_of(node.node("argument")?))
        }
        "CallExpression" => writing_call_key(scopes, node),
        _ => None,
    }
}

fn setup_name(call: Node) -> String {
    let Some(callee) = call.node("callee") else {
        return String::new();
    };
    if callee.is("Identifier") {
        name_of(callee)
    } else {
        callee_name(callee)
    }
}

fn is_file_setup(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let statement = call.parent().filter(|statement| statement.is("ExpressionStatement"));
    statement
        .and_then(|statement| statement.parent())
        .is_some_and(|program| program.is("Program"))
        && FILE_SETUP_CALLS.contains(&setup_name(call).as_str())
}

pub fn runs_per_test(node: Node) -> bool {
    node.ancestors()
        .filter(|ancestor| is_function(*ancestor))
        .last()
        .is_some_and(|outermost| !is_file_setup(outermost))
}

pub fn write_message(key: &str) -> &'static str {
    if key == ENV_KEY {
        return UNRESTORED_ENV_WRITE;
    }
    if STORAGE_KEYS.contains(&key) {
        return UNRESTORED_STORAGE_WRITE;
    }
    if key == COOKIE_KEY {
        return UNRESTORED_COOKIE_WRITE;
    }
    if key == DIRECTORY_KEY {
        UNRESTORED_DIRECTORY_CHANGE
    } else {
        UNRESTORED_GLOBAL_WRITE
    }
}

const UNRESTORED_ENV_WRITE: &str = "This write to `process.env` stays for the tests that follow, so they pass or fail depending on the order they run in. Use `vi.stubEnv(name, value)` with `afterEach(() => { vi.unstubAllEnvs(); })`, or save the old value and put it back in `afterEach` or `finally`.";
const UNRESTORED_GLOBAL_WRITE: &str = "This global override stays for the tests that follow, so they pass or fail depending on the order they run in. Use `vi.stubGlobal`, `vi.spyOn(object, name)` or `vi.useFakeTimers()` and restore them in `afterEach`, or save the old value and put it back in `afterEach` or `finally`.";
const UNRESTORED_STORAGE_WRITE: &str = "This storage entry stays for the tests that follow, so they pass or fail depending on the order they run in. Clear it after each test: `afterEach(() => { localStorage.clear(); });` (`sessionStorage.clear()` for session storage), or remove the key in `finally`.";
const UNRESTORED_COOKIE_WRITE: &str = "This cookie stays for the tests that follow, so they pass or fail depending on the order they run in. Expire it after each test (`afterEach(() => { document.cookie = 'session=; max-age=0'; })`), or save `document.cookie` and put it back in `afterEach` or `finally`.";
const UNRESTORED_DIRECTORY_CHANGE: &str = "This working directory change stays for the tests that follow, so relative paths in them resolve from a different folder. Pass the folder to the code under test instead, or save `process.cwd()` and change back to it in `afterEach` or `finally`.";
