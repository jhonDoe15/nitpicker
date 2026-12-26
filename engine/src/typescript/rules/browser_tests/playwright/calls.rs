//! `parseFnCall` of eslint-plugin-playwright: which Playwright function a call is, and for an `expect` call its
//! modifiers and matcher. The plugin's settings (global aliases, messages) are not read: a file group that sets them
//! stays with the plugin.
use super::references::{Givens, imported_name};
use super::{is_identifier, is_supported_accessor, string_value};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, View};
use std::cell::OnceCell;
use std::collections::HashMap;

const HOOKS: [&str; 4] = ["afterAll", "afterEach", "beforeAll", "beforeEach"];
const DESCRIBE_TAILS: [&str; 16] = [
    "",
    ".only",
    ".skip",
    ".fixme",
    ".fixme.only",
    ".configure",
    ".serial",
    ".serial.only",
    ".serial.skip",
    ".serial.fixme",
    ".serial.fixme.only",
    ".parallel",
    ".parallel.only",
    ".parallel.skip",
    ".parallel.fixme",
    ".parallel.fixme.only",
];
const TESTS: [&str; 10] = [
    "test",
    "test.fail",
    "test.fail.only",
    "test.fixme",
    "test.only",
    "test.skip",
    "test.step",
    "test.step.skip",
    "test.slow",
    "test.use",
];
const EXTEND_DEPTH: usize = 64;

/// `VALID_CHAINS`.
fn is_valid_chain(links: &str) -> bool {
    let described = |head: &str| {
        links
            .strip_prefix(head)
            .is_some_and(|tail| DESCRIBE_TAILS.contains(&tail))
    };
    HOOKS.contains(&links)
        || HOOKS.iter().any(|hook| links.strip_prefix("test.") == Some(hook))
        || described("describe")
        || described("test.describe")
        || TESTS.contains(&links)
}

fn group_of(name: &str) -> &'static str {
    match name {
        "step" => "step",
        "expect" => "expect",
        "describe" => "describe",
        "test" => "test",
        _ if HOOKS.contains(&name) => "hook",
        _ => "unknown",
    }
}

#[derive(Clone)]
pub struct FnCall<'v> {
    pub head: Node<'v>,
    pub kind: &'static str,
    pub matcher_args: Vec<Node<'v>>,
    pub matcher_name: String,
    pub modifiers: Vec<Node<'v>>,
}

#[derive(Clone)]
enum Parsed<'v> {
    Nothing,
    Call(FnCall<'v>),
}

struct Chain<'v> {
    nodes: Vec<Node<'v>>,
    leaves: Vec<u32>,
}

impl<'v> Chain<'v> {
    fn of(call: Node<'v>) -> Option<Chain<'v>> {
        let mut chain = Chain {
            nodes: Vec::new(),
            leaves: Vec::new(),
        };
        chain.build(call, false).then_some(chain)
    }

    fn build(&mut self, node: Node<'v>, inside_call: bool) -> bool {
        if is_supported_accessor(node) {
            if inside_call {
                self.leaves.push(node.index);
            }
            self.nodes.push(node);
            return true;
        }
        let part = |key: &str| node.node(key);
        match node.kind() {
            "TaggedTemplateExpression" => part("tag").is_some_and(|tag| self.build(tag, false)),
            "MemberExpression" => {
                let object = part("object").is_some_and(|object| self.build(object, false));
                object && part("property").is_some_and(|property| self.build(property, inside_call))
            }
            "CallExpression" => part("callee").is_some_and(|callee| self.build(callee, true)),
            _ => false,
        }
    }

    fn is_leaf(&self, node: Node) -> bool {
        self.leaves.contains(&node.index)
    }
}

pub struct Calls<'s, 'a, 'v> {
    pub scopes: &'s Scopes<'a, 'v>,
    view: &'v View,
    givens: OnceCell<Givens>,
    cache: HashMap<u32, Parsed<'v>>,
}

impl<'s, 'a, 'v> Calls<'s, 'a, 'v> {
    pub fn new(view: &'v View, scopes: &'s Scopes<'a, 'v>) -> Self {
        Calls {
            scopes,
            view,
            givens: OnceCell::new(),
            cache: HashMap::new(),
        }
    }

    pub fn dereference(&self, node: Option<Node<'v>>) -> Option<Node<'v>> {
        self.givens.get_or_init(|| Givens::of(self.view)).dereference(node)
    }

    /// `parseFnCall`: the call when it is a Playwright function; nothing when it is not, or when the plugin gives a
    /// reason.
    pub fn parse(&mut self, call: Node<'v>) -> Option<FnCall<'v>> {
        if !self.cache.contains_key(&call.index) {
            let parsed = self.parsed(call);
            self.cache.insert(call.index, parsed);
        }
        match self.cache.get(&call.index) {
            Some(Parsed::Call(found)) => Some(found.clone()),
            _ => None,
        }
    }

    /// `resolveToPlaywrightFn`: the name the head stands for, and the name it was imported as when an import renamed
    /// it.
    fn resolved(&self, head: Node<'v>) -> (Option<String>, String) {
        let ident = string_value(Some(head));
        let local = if ident == "expect" || ident.ends_with("Expect") {
            "expect".to_string()
        } else {
            ident
        };
        if local == "test" || local == "expect" {
            return (None, local);
        }
        (imported_name(self.scopes, head), local)
    }

    fn is_test_extend(&self, node: Node<'v>, depth: usize) -> bool {
        let Some(callee) = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))
        else {
            return false;
        };
        if string_value(callee.node("property")) != "extend" || depth > EXTEND_DEPTH {
            return false;
        }
        let Some(object) = callee.node("object").filter(|object| object.is("Identifier")) else {
            return false;
        };
        let (original, local) = self.resolved(object);
        if original.unwrap_or(local) == "test" {
            return true;
        }
        self.dereference(Some(object))
            .is_some_and(|found| self.is_test_extend(found, depth + 1))
    }

    fn parsed(&self, call: Node<'v>) -> Parsed<'v> {
        let Some(chain) = Chain::of(call).filter(|chain| !chain.nodes.is_empty()) else {
            return Parsed::Nothing;
        };
        let first = chain.nodes[0];
        let mut rest: Vec<Node<'v>> = chain.nodes[1..].to_vec();
        let (original, local) = self.resolved(first);
        let mut name = original.unwrap_or(local);
        let mut links: Vec<String> = std::iter::once(name.clone())
            .chain(rest.iter().map(|link| string_value(Some(*link))))
            .collect();
        if group_of(&name) == "unknown"
            && self
                .dereference(Some(first))
                .is_some_and(|found| self.is_test_extend(found, 0))
        {
            name = "test".to_string();
            links[0].clone_from(&name);
        }
        if name == "test" && links.len() > 1 && group_of(&links[1]) != "unknown" {
            name.clone_from(&links[1]);
        }
        if name != "expect" && !is_valid_chain(&links.join(".")) {
            return Parsed::Nothing;
        }
        let group = group_of(&name);
        if group == "expect" {
            let mut stage_matchers = chain.is_leaf(first);
            if is_identifier(rest.first().copied(), Some("expect")) {
                stage_matchers = chain.is_leaf(rest[0]);
                rest.remove(0);
            }
            return expect_call(&chain, first, &rest, stage_matchers);
        }
        let inner = &chain.nodes[..chain.nodes.len() - 1];
        if inner
            .iter()
            .any(|link| !link.parent().is_some_and(|parent| parent.is("MemberExpression")))
        {
            return Parsed::Nothing;
        }
        if call
            .parent()
            .is_some_and(|parent| parent.is("CallExpression") || parent.is("MemberExpression"))
        {
            return Parsed::Nothing;
        }
        let arguments = call.list("arguments");
        let last_is_function = arguments.last().copied().flatten().is_some_and(is_function);
        let kind = match name.as_str() {
            "describe" if !last_is_function => "config",
            "test" if arguments.len() < 2 || !last_is_function => "config",
            _ => group,
        };
        let found = FnCall {
            head: first,
            kind,
            matcher_args: Vec::new(),
            matcher_name: String::new(),
            modifiers: Vec::new(),
        };
        Parsed::Call(found)
    }
}

fn is_function(node: Node) -> bool {
    node.is("ArrowFunctionExpression") || node.is("FunctionExpression")
}

enum Matched<'v> {
    Matcher(Node<'v>, Vec<Node<'v>>),
    Unknown,
    NotFound,
    Nothing,
}

/// `findModifiersAndMatcher`.
fn modifiers_and_matcher<'v>(chain: &Chain<'v>, members: &[Node<'v>], mut stage_matchers: bool) -> Matched<'v> {
    let mut modifiers: Vec<Node<'v>> = Vec::new();
    for member in members {
        let name = string_value(Some(*member));
        if name == "soft" || name == "poll" {
            let soft_then_poll =
                name == "poll" && !stage_matchers && modifiers.len() == 1 && string_value(Some(modifiers[0])) == "soft";
            if !modifiers.is_empty() && !soft_then_poll {
                return Matched::Unknown;
            }
        } else if name == "resolves" || name == "rejects" {
            let last = string_value(modifiers.last().copied());
            if !last.is_empty() && last != "soft" && last != "poll" {
                return Matched::Unknown;
            }
        } else if name != "not" {
            if !stage_matchers {
                return Matched::Nothing;
            }
            let parent = member.parent().filter(|parent| parent.is("MemberExpression"));
            let called = parent
                .and_then(|parent| parent.parent())
                .filter(|outer| outer.is("CallExpression"));
            return match called {
                Some(_) => Matched::Matcher(*member, modifiers),
                None => Matched::Unknown,
            };
        }
        if chain.is_leaf(*member) {
            stage_matchers = true;
        }
        modifiers.push(*member);
    }
    Matched::NotFound
}

fn expect_call<'v>(chain: &Chain<'v>, head: Node<'v>, members: &[Node<'v>], stage_matchers: bool) -> Parsed<'v> {
    let matched = modifiers_and_matcher(chain, members, stage_matchers);
    let (matcher, modifiers) = match matched {
        Matched::Nothing => return Parsed::Nothing,
        Matched::Matcher(matcher, modifiers) => (matcher, modifiers),
        Matched::Unknown | Matched::NotFound => return Parsed::Nothing,
    };
    let outer = matcher
        .parent()
        .and_then(|member| member.parent())
        .expect("a matcher sits in a called member");
    let found = FnCall {
        head,
        kind: "expect",
        matcher_args: outer.nodes("arguments"),
        matcher_name: string_value(Some(matcher)),
        modifiers,
    };
    Parsed::Call(found)
}
