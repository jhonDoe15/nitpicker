//! `stable/stable-key.mts`: a digest that only derives a cache, shard or stable id is not a security use.
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

static STABLE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)cache_?key|shard|partition|bucket|dedup|stable_?id").expect("pattern"));
const DIGEST_CALLS: [&str; 3] = ["createHash", "hash", "digest"];
static SECRET_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)pass|pwd|^pw|pw$|^pin|pin$|pin.?code|hmac|encrypt|master.?key|secret|token|credential",
        r"|api_?key|private_?key|salt|signature|session|nonce|otp|authori|authentic",
    ))
    .expect("pattern")
});
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z_][0-9A-Za-z_]*").expect("pattern"));

fn function_name(function: Node) -> Option<String> {
    let named = if function.is("FunctionDeclaration") {
        function.node("id")
    } else {
        let holder = function.parent()?;
        match holder.kind() {
            "VariableDeclarator" => holder.node("id"),
            "Property" | "MethodDefinition" | "PropertyDefinition" => holder.node("key"),
            _ => None,
        }
    };
    named
        .filter(|name| name.is("Identifier"))
        .and_then(|name| name.name())
        .map(Cow::into_owned)
}

fn is_digest_call(node: Node) -> bool {
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
        return false;
    };
    let target = if callee.is("MemberExpression") {
        callee.node("property")
    } else {
        Some(callee)
    };
    let name = target
        .filter(|target| target.is("Identifier"))
        .and_then(|target| target.name());
    name.is_some_and(|name| DIGEST_CALLS.contains(&name.as_ref()))
}

fn declared_name(node: Node) -> Option<String> {
    let name = match node.kind() {
        "ClassDeclaration" | "ClassExpression" | "VariableDeclarator" => node.node("id"),
        "Property" | "MethodDefinition" | "PropertyDefinition" => node.node("key"),
        _ => {
            return Some(node)
                .filter(|node| is_function_node(*node))
                .and_then(function_name);
        }
    };
    name.filter(|name| name.is("Identifier"))
        .and_then(|name| name.name())
        .map(Cow::into_owned)
}

fn names_secret(words: &str) -> bool {
    WORD.find_iter(words).any(|word| SECRET_WORD.is_match(word.as_str()))
}

pub fn derives_stable_key(text: &str, node: Node) -> bool {
    if !is_digest_call(node) {
        return false;
    }
    let mut named = node
        .ancestors()
        .filter(|ancestor| is_function_node(*ancestor))
        .filter_map(|function| Some((function, function_name(function)?)));
    let Some((function, _)) = named.next().filter(|(_, name)| STABLE_NAME.is_match(name)) else {
        return false;
    };
    let mut around = std::iter::once(function)
        .chain(function.ancestors())
        .filter_map(declared_name);
    !names_secret(&text[function.start() as usize..function.end() as usize]) && !around.any(|name| names_secret(&name))
}
