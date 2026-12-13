//! `parseVitestFnCall` of @vitest/eslint-plugin 1.6.27 (MIT): what a call to the test API is, on the ESTree-shaped view.
mod expect;
mod resolve;

use super::super::support::scope::Scopes;
use super::super::support::view::Node;
use super::super::testing_library::nodes::accessor;
use resolve::{Head, HeadKind, resolve_head};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;

pub const TEST_CASE_NAMES: [&str; 6] = ["fit", "it", "test", "xit", "xtest", "bench"];
const DESCRIBE_NAMES: [&str; 3] = ["describe", "fdescribe", "xdescribe"];
const HOOK_NAMES: [&str; 6] = ["beforeAll", "beforeEach", "afterAll", "afterEach", "aroundEach", "aroundAll"];
/// `ModifierName`: the names `valid-expect` takes for a modifier left uncalled.
pub const MODIFIER_NAMES: [&str; 14] = [
    "to", "have", "not", "rejects", "resolves", "returns", "branded", "asserts", "constructorParameters", "parameters", "thisParameter",
    "guards", "instance", "items",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Describe,
    Test,
    Hook,
    Expect,
    ExpectTypeOf,
    Vi,
    Unknown,
}

pub struct FnCall<'v> {
    pub name: String,
    pub head: Node<'v>,
    pub members: Vec<Node<'v>>,
    pub kind: Kind,
    pub matcher: Option<Node<'v>>,
    pub expect_api: Option<String>,
    pub expect_call: Option<Node<'v>>,
    pub modifiers: Vec<Node<'v>>,
}

/// A parsed call, or why an `expect` chain is not one (`matcher-not-found`, `matcher-not-called`, `modifier-unknown`).
pub enum Parsed<'v> {
    Call(FnCall<'v>),
    Reason(&'static str),
}

fn valid_chains() -> &'static HashSet<&'static str> {
    static CHAINS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    CHAINS.get_or_init(|| include_str!("chains.txt").lines().collect())
}

fn kind_of(name: &str) -> Kind {
    match name {
        "expect" => Kind::Expect,
        "expectTypeOf" => Kind::ExpectTypeOf,
        "vi" | "vitest" => Kind::Vi,
        _ if DESCRIBE_NAMES.contains(&name) => Kind::Describe,
        _ if TEST_CASE_NAMES.contains(&name) => Kind::Test,
        _ if HOOK_NAMES.contains(&name) => Kind::Hook,
        _ => Kind::Unknown,
    }
}

/// `getNodeName`.
pub fn node_name(node: Node) -> Option<String> {
    if let Some(value) = accessor(Some(node)) {
        return Some(value);
    }
    match node.kind() {
        "TaggedTemplateExpression" => node_name(node.node("tag")?),
        "MemberExpression" => Some(format!("{}.{}", node_name(node.node("object")?)?, node_name(node.node("property")?)?)),
        "NewExpression" | "CallExpression" => node_name(node.node("callee")?),
        _ => None,
    }
}

/// `getNodeChain`: the accessor nodes of a call's callee, from its head.
fn node_chain(node: Node) -> Option<Vec<Node>> {
    if accessor(Some(node)).is_some() {
        return Some(vec![node]);
    }
    match node.kind() {
        "TaggedTemplateExpression" => node_chain(node.node("tag")?),
        "MemberExpression" => {
            let mut chain = node_chain(node.node("object")?)?;
            chain.extend(node_chain(node.node("property")?)?);
            Some(chain)
        }
        "CallExpression" => node_chain(node.node("callee")?),
        _ => None,
    }
}

fn value(node: Node) -> String {
    accessor(Some(node)).unwrap_or_default()
}

/// The parses of one file, each call parsed once as the plugin caches them.
pub struct Calls<'s, 'a, 'v> {
    scopes: &'s Scopes<'a, 'v>,
    parsed: HashMap<u32, Option<Rc<Parsed<'v>>>>,
}

impl<'s, 'a, 'v> Calls<'s, 'a, 'v> {
    pub fn new(scopes: &'s Scopes<'a, 'v>) -> Self {
        Calls { scopes, parsed: HashMap::new() }
    }

    pub fn scopes(&self) -> &'s Scopes<'a, 'v> {
        self.scopes
    }

    /// `parseVitestFnCallWithReason`.
    pub fn with_reason(&mut self, node: Node<'v>) -> Option<Rc<Parsed<'v>>> {
        if let Some(found) = self.parsed.get(&node.index) {
            return found.clone();
        }
        let found = self.parse(node).map(Rc::new);
        self.parsed.insert(node.index, found.clone());
        found
    }

    /// `parseVitestFnCall`.
    pub fn call(&mut self, node: Node<'v>) -> Option<Rc<Parsed<'v>>> {
        self.with_reason(node).filter(|parsed| matches!(**parsed, Parsed::Call(_)))
    }

    pub fn kind(&mut self, node: Node<'v>) -> Option<Kind> {
        match self.call(node).as_deref() {
            Some(Parsed::Call(call)) => Some(call.kind),
            _ => None,
        }
    }

    /// `isTypeOfVitestFnCall`.
    pub fn is(&mut self, node: Node<'v>, kinds: &[Kind]) -> bool {
        self.kind(node).is_some_and(|kind| kinds.contains(&kind))
    }

    fn parse(&self, node: Node<'v>) -> Option<Parsed<'v>> {
        let callee = node.node("callee")?;
        let chain = node_chain(node)?;
        let (first, rest) = chain.split_first()?;
        let last = value(*chain.last()?);
        let wrapped = callee.is("CallExpression") || callee.is("TaggedTemplateExpression");
        if last == "each" && !wrapped || callee.is("TaggedTemplateExpression") && last != "each" {
            return None;
        }
        let Head { kind: head_kind, original, local } = resolve_head(self.scopes, node, &value(*first))?;
        let name = original.unwrap_or(local);
        let links: Vec<String> = std::iter::once(name.clone()).chain(rest.iter().map(|member| value(*member))).collect();
        let api = matches!(name.as_str(), "vi" | "vitest" | "expect" | "expectTypeOf");
        if head_kind != HeadKind::TestContext && !api && !valid_chains().contains(links.join(".").as_str()) {
            return None;
        }
        let kind = kind_of(&name);
        let call = FnCall {
            name,
            head: *first,
            members: rest.to_vec(),
            kind,
            matcher: None,
            expect_api: None,
            expect_call: None,
            modifiers: Vec::new(),
        };
        if kind == Kind::Expect || kind == Kind::ExpectTypeOf {
            let top = expect::top_most_call(node);
            return if kind == Kind::Expect { expect::parse_expect(node, top, call) } else { expect::parse_expect_type_of(node, top, call) };
        }
        let parent_kind = |member: &Node| member.parent().is_some_and(|parent| parent.is("MemberExpression"));
        if !chain[..chain.len() - 1].iter().all(parent_kind) {
            return None;
        }
        if node.parent().is_some_and(|parent| parent.is("CallExpression") || parent.is("MemberExpression")) {
            return None;
        }
        Some(Parsed::Call(call))
    }
}
