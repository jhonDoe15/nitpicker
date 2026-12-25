//! `parseVitestFnCall` of @vitest/eslint-plugin 1.6.27 (MIT) and `parseJestFnCall` of eslint-plugin-jest 29.17.0 (MIT):
//! what a call to the test API is, on the ESTree-shaped view. The two parsers differ in the names they know, the chains
//! they accept, the `expect` chain grammar and the test context vitest passes to a callback, so one parser takes a
//! `Dialect`. Where the test API may be imported from is part of the `Runner` the parser is made for, so every rule
//! that asks the parser resolves imports the same way.
mod expect;
mod resolve;

use super::super::support::scope::Scopes;
use super::super::support::view::Node;
use super::super::testing_library::nodes::accessor;
pub use expect::top_most_call;
use resolve::{Head, HeadKind, resolve_head};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;

pub const TEST_CASE_NAMES: [&str; 6] = ["fit", "it", "test", "xit", "xtest", "bench"];
const DESCRIBE_NAMES: [&str; 3] = ["describe", "fdescribe", "xdescribe"];
const HOOK_NAMES: [&str; 6] = [
    "beforeAll",
    "beforeEach",
    "afterAll",
    "afterEach",
    "aroundEach",
    "aroundAll",
];
const JEST_TEST_CASE_NAMES: [&str; 5] = ["fit", "it", "test", "xit", "xtest"];
const JEST_HOOK_NAMES: [&str; 4] = ["beforeAll", "beforeEach", "afterAll", "afterEach"];
/// `ModifierName`: the names `valid-expect` takes for a modifier left uncalled.
pub const MODIFIER_NAMES: [&str; 14] = [
    "to",
    "have",
    "not",
    "rejects",
    "resolves",
    "returns",
    "branded",
    "asserts",
    "constructorParameters",
    "parameters",
    "thisParameter",
    "guards",
    "instance",
    "items",
];

/// Which plugin's `parseXFnCall` the parser follows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dialect {
    Vitest,
    Jest,
}

/// A test-runner plugin namespace: the parser it follows, and the package whose named imports are its test API. For
/// eslint-plugin-jest that package is `settings.jest.globalPackage`, which nitpicker's preset sets to `node:test` for its
/// `node-test` namespace and to `mocha` for `mocha`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Runner {
    pub dialect: Dialect,
    pub namespace: &'static str,
    pub package: &'static str,
    /// A default import or a whole `require` of the package is its `test` export, as the preset's `node-test` plugin
    /// (`node-test-plugin.mts`) presents them to the jest rules.
    pub default_is_test: bool,
}

pub const VITEST: Runner = Runner {
    dialect: Dialect::Vitest,
    namespace: "vitest",
    package: "vitest",
    default_is_test: false,
};
pub const JEST: Runner = Runner {
    dialect: Dialect::Jest,
    namespace: "jest",
    package: "@jest/globals",
    default_is_test: false,
};
pub const NODE_TEST: Runner = Runner {
    dialect: Dialect::Jest,
    namespace: "node-test",
    package: "node:test",
    default_is_test: true,
};
pub const MOCHA: Runner = Runner {
    dialect: Dialect::Jest,
    namespace: "mocha",
    package: "mocha",
    default_is_test: false,
};

impl Dialect {
    fn test_names(self) -> &'static [&'static str] {
        match self {
            Dialect::Vitest => &TEST_CASE_NAMES,
            Dialect::Jest => &JEST_TEST_CASE_NAMES,
        }
    }

    fn hook_names(self) -> &'static [&'static str] {
        match self {
            Dialect::Vitest => &HOOK_NAMES,
            Dialect::Jest => &JEST_HOOK_NAMES,
        }
    }

    /// The names that are valid with any chain: the runner object and `expect`.
    fn is_api(self, name: &str) -> bool {
        match self {
            Dialect::Vitest => matches!(name, "vi" | "vitest" | "expect" | "expectTypeOf"),
            Dialect::Jest => matches!(name, "jest" | "expect"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Describe,
    Test,
    Hook,
    Expect,
    ExpectTypeOf,
    /// The runner object: `vi` or `vitest`, `jest`.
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

fn valid_chains(dialect: Dialect) -> &'static HashSet<&'static str> {
    static VITEST: OnceLock<HashSet<&'static str>> = OnceLock::new();
    static JEST: OnceLock<HashSet<&'static str>> = OnceLock::new();
    match dialect {
        Dialect::Vitest => VITEST.get_or_init(|| include_str!("chains.txt").lines().collect()),
        Dialect::Jest => JEST.get_or_init(|| include_str!("jest-chains.txt").lines().collect()),
    }
}

fn kind_of(dialect: Dialect, name: &str) -> Kind {
    match name {
        "expect" => Kind::Expect,
        "expectTypeOf" if dialect == Dialect::Vitest => Kind::ExpectTypeOf,
        "vi" | "vitest" if dialect == Dialect::Vitest => Kind::Vi,
        "jest" if dialect == Dialect::Jest => Kind::Vi,
        _ if DESCRIBE_NAMES.contains(&name) => Kind::Describe,
        _ if dialect.test_names().contains(&name) => Kind::Test,
        _ if dialect.hook_names().contains(&name) => Kind::Hook,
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
        "MemberExpression" => Some(format!(
            "{}.{}",
            node_name(node.node("object")?)?,
            node_name(node.node("property")?)?
        )),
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
    runner: Runner,
    dialect: Dialect,
    parsed: HashMap<u32, Option<Rc<Parsed<'v>>>>,
}

impl<'s, 'a, 'v> Calls<'s, 'a, 'v> {
    pub fn new(scopes: &'s Scopes<'a, 'v>, runner: Runner) -> Self {
        Calls {
            scopes,
            runner,
            dialect: runner.dialect,
            parsed: HashMap::new(),
        }
    }

    pub fn scopes(&self) -> &'s Scopes<'a, 'v> {
        self.scopes
    }

    /// `parseVitestFnCallWithReason` and `parseJestFnCallWithReason`.
    pub fn with_reason(&mut self, node: Node<'v>) -> Option<Rc<Parsed<'v>>> {
        if let Some(found) = self.parsed.get(&node.index) {
            return found.clone();
        }
        let found = self.parse(node).map(Rc::new);
        self.parsed.insert(node.index, found.clone());
        found
    }

    /// `parseVitestFnCall` and `parseJestFnCall`.
    pub fn call(&mut self, node: Node<'v>) -> Option<Rc<Parsed<'v>>> {
        self.with_reason(node)
            .filter(|parsed| matches!(**parsed, Parsed::Call(_)))
    }

    pub fn kind(&mut self, node: Node<'v>) -> Option<Kind> {
        match self.call(node).as_deref() {
            Some(Parsed::Call(call)) => Some(call.kind),
            _ => None,
        }
    }

    /// `resolveScope(getScope(node), name)` is null: no scope of the file defines the name.
    pub fn is_global(&self, node: Node<'v>, name: &str) -> bool {
        resolve::resolve_scope(self.scopes, node, name, self.runner).is_none()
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
        let Head {
            kind: head_kind,
            original,
            local,
        } = resolve_head(self.scopes, node, &value(*first), self.runner)?;
        let name = original.unwrap_or(local);
        let links: Vec<String> = std::iter::once(name.clone())
            .chain(rest.iter().map(|member| value(*member)))
            .collect();
        let api = self.dialect.is_api(&name);
        if head_kind != HeadKind::TestContext && !api && !valid_chains(self.dialect).contains(links.join(".").as_str())
        {
            return None;
        }
        let kind = kind_of(self.dialect, &name);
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
            return match (kind, self.dialect) {
                (Kind::ExpectTypeOf, _) => expect::parse_expect_type_of(node, top, call),
                (_, Dialect::Jest) => expect::parse_jest_expect(node, top, call),
                _ => expect::parse_expect(node, top, call),
            };
        }
        let parent_kind = |member: &Node| member.parent().is_some_and(|parent| parent.is("MemberExpression"));
        if !chain[..chain.len() - 1].iter().all(parent_kind) {
            return None;
        }
        if node
            .parent()
            .is_some_and(|parent| parent.is("CallExpression") || parent.is("MemberExpression"))
        {
            return None;
        }
        Some(Parsed::Call(call))
    }
}
