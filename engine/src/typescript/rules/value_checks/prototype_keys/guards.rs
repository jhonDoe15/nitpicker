//! Whether a loop body or its function skips the special keys. Ported from `key-guards.mts`.
use super::loops::name_is;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const SPECIAL_KEYS: [&str; 3] = ["__proto__", "constructor", "prototype"];
const FILTER_METHODS: [&str; 3] = ["has", "includes", "test"];
const GUARD_NAMES: [&str; 6] = ["proto", "unsafe", "dangerous", "forbidden", "blocked", "isplain"];

static OWN_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("^hasOwn(Property)?$").expect("pattern"));
static OWN_TEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new("hasOwn(Property)?$").expect("pattern"));

fn callee_name(call: Node, text_of: &dyn Fn(Node) -> String) -> String {
    match call.node("callee") {
        Some(callee) if callee.is("MemberExpression") => callee
            .node("property")
            .and_then(|property| property.name())
            .map(|name| name.into_owned())
            .unwrap_or_default(),
        Some(callee) => text_of(callee),
        None => String::new(),
    }
}

fn check_texts(call: Node, text_of: &dyn Fn(Node) -> String) -> Vec<String> {
    let owner = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("object"));
    let first = call.list("arguments").first().copied().flatten();
    [owner, first].into_iter().flatten().map(text_of).collect()
}

fn is_own_check(name: &str, text: &str) -> bool {
    OWN_NAME.is_match(name) || (name == "call" && OWN_TEXT.is_match(text))
}

/// `guardsTarget`: a special-key literal, a filter on the key, a guard-named call or an own-property check on the target
/// anywhere in the enclosing function (or the file).
pub fn guards_target(body: Node, target: &str, key: &str, text_of: &dyn Fn(Node) -> String) -> bool {
    let root = body
        .ancestors()
        .find(|ancestor| is_function(*ancestor))
        .or_else(|| body.ancestors().last())
        .unwrap_or(body);
    root.descendants().into_iter().any(|current| {
        if current.is("Literal")
            && current
                .text("value")
                .is_some_and(|value| SPECIAL_KEYS.contains(&value.as_ref()))
        {
            return true;
        }
        if !current.is("CallExpression") {
            return false;
        }
        let name = callee_name(current, text_of);
        let texts = check_texts(current, text_of);
        let filters_key = FILTER_METHODS.contains(&name.as_str())
            && current
                .nodes("arguments")
                .into_iter()
                .any(|argument| name_is(Some(argument), key));
        let lower = name.to_ascii_lowercase();
        filters_key
            || GUARD_NAMES.iter().any(|guard| lower.contains(guard))
            || (is_own_check(&name, texts.first().map_or("", String::as_str))
                && texts.iter().any(|text| text == target))
    })
}
