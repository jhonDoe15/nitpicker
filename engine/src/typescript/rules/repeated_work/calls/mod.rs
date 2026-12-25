//! `no-repeated-call` and `call-shapes.mts`: calls that look costly and pure, the same call by its tokens, and calls
//! into the file system.
pub mod recursion;
pub mod repeated_call;
pub mod tested;

use super::{is_global, plain};
use crate::typescript::rules::repeated_runs::{is_function, member_chain, member_name, some_node};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::time_zones::bindings::library_binding;
use crate::typescript::with_tokens;
use std::borrow::Cow;
use std::cell::OnceCell;

const CHEAP: &[&str] = &[
    "at",
    "basename",
    "dirname",
    "extname",
    "padEnd",
    "padStart",
    "replace",
    "replaceAll",
    "slice",
    "split",
    "substr",
    "substring",
    "toLowerCase",
    "toUpperCase",
    "trim",
    "trimEnd",
    "trimStart",
    "charAt",
    "charCodeAt",
    "codePointAt",
    "endsWith",
    "get",
    "getAttribute",
    "getItem",
    "has",
    "hasOwnProperty",
    "includes",
    "indexOf",
    "item",
    "size",
    "startsWith",
    "toString",
    "valueOf",
];
const VERBS: &[&str] = &[
    "accept",
    "acquire",
    "add",
    "advance",
    "append",
    "apply",
    "call",
    "clear",
    "close",
    "consume",
    "create",
    "dec",
    "decrement",
    "delete",
    "dequeue",
    "eat",
    "emit",
    "enqueue",
    "exec",
    "expect",
    "fetch",
    "generate",
    "inc",
    "increment",
    "insert",
    "lex",
    "match",
    "next",
    "now",
    "open",
    "poll",
    "pop",
    "post",
    "push",
    "put",
    "random",
    "read",
    "release",
    "remove",
    "reset",
    "run",
    "save",
    "scan",
    "send",
    "set",
    "shift",
    "skip",
    "splice",
    "start",
    "stop",
    "take",
    "test",
    "unshift",
    "update",
    "uuid",
    "write",
];
const FS_PACKAGES: &[&str] = &["fs", "node:fs", "fs/promises", "node:fs/promises", "fs-extra"];
const KEPT_GLOBALS: &[&str] = &["JSON", "structuredClone"];
const UNSETTLED: &[&str] = &[
    "AssignmentExpression",
    "AwaitExpression",
    "CallExpression",
    "ImportExpression",
    "NewExpression",
    "TaggedTemplateExpression",
    "UpdateExpression",
    "YieldExpression",
];

/// `isVerb`: the name, leading `_`, `$` and `#` left out, is a verb or starts with one followed by a new word.
pub fn is_verb(raw: &str) -> bool {
    let name = raw.trim_start_matches(['_', '$', '#']);
    VERBS.iter().any(|verb| {
        name == *verb
            || name
                .strip_prefix(verb)
                .and_then(|rest| rest.chars().next())
                .is_some_and(|next| next.is_ascii_uppercase() || next.is_ascii_digit() || next == '_' || next == '$')
    })
}

/// `isSettled`: no call, write, await or function under the node.
pub fn is_settled(node: Node) -> bool {
    !some_node(node, &mut |child| {
        UNSETTLED.contains(&child.kind()) || is_function(child)
    })
}

fn callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return callee.name().map(Cow::into_owned);
    }
    member_name(callee)
}

fn is_global_helper(scopes: &Scopes, callee: Node) -> bool {
    let root = *member_chain(callee).last().expect("chain");
    root.is("Identifier")
        && !KEPT_GLOBALS.contains(&root.name().unwrap_or_default().as_ref())
        && is_global(scopes, root)
}

/// `isCostlyPureLooking`: a call by a name that is neither cheap nor a verb, with settled arguments.
pub fn is_costly_pure_looking(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee").map(plain) else {
        return false;
    };
    let Some(name) = callee_name(callee) else { return false };
    let arguments = call.nodes("arguments");
    !arguments.is_empty()
        && !CHEAP.contains(&name.as_str())
        && !is_verb(&name)
        && !is_global_helper(scopes, callee)
        && is_settled(callee)
        && arguments.iter().all(|argument| is_settled(*argument))
}

/// `isFsCall`: the root of the callee comes from a file system package.
pub fn is_fs_call(scopes: &Scopes, callee: Node) -> bool {
    let root = *member_chain(callee).last().expect("chain");
    root.is("Identifier") && library_binding(scopes, root, FS_PACKAGES).is_some()
}

/// The tokens of the file, read once when a rule first compares two calls.
pub struct Tokens<'t> {
    path: &'t str,
    text: &'t str,
    spans: OnceCell<Vec<(u32, u32)>>,
}

impl<'t> Tokens<'t> {
    pub fn of(path: &'t str, text: &'t str) -> Tokens<'t> {
        Tokens {
            path,
            text,
            spans: OnceCell::new(),
        }
    }

    /// `getTokens(node)` joined by spaces.
    fn words(&self, node: Node) -> String {
        let spans = self.spans.get_or_init(|| {
            with_tokens(self.path, self.text, |file| {
                file.tokens.iter().map(|token| (token.start(), token.end())).collect()
            })
        });
        let first = spans.partition_point(|(start, _)| *start < node.start());
        let words: Vec<&str> = spans[first..]
            .iter()
            .take_while(|(_, end)| *end <= node.end())
            .map(|(start, end)| &self.text[*start as usize..*end as usize])
            .collect();
        words.join(" ")
    }

    /// `sameCall`: the two nodes have the same tokens.
    pub fn same(&self, first: Node, second: Node) -> bool {
        self.words(first) == self.words(second)
    }
}
