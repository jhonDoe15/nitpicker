//! The @vitest/eslint-plugin 1.6.27 rules (MIT) the preset enables whose oxlint ports report differently, ported:
//! expect-expect, no-conditional-expect, no-conditional-in-test, no-identical-title and valid-expect. The same five rules
//! of eslint-plugin-jest 29.17.0 (MIT) run on the same walk with the jest call parser (`Dialect::Jest`), and so do four
//! jest rules whose oxlint ports word their messages differently (`jest_tests`). One walk with
//! ESLint's enter and exit order serves all of them. Options come per file as the JSON setting `<plugin>/<rule>.options`
//! (`vitest/expect-expect.options`, `jest/expect-expect.options`), the rule's options array; a file without it does not
//! run the rule. The plugins' `vitest` and `jest` settings are not read: a configuration that sets them keeps the rules
//! on the plugin.
mod calls;
mod conditional;
mod expect_expect;
mod jest_tests;
mod titles;
mod valid_expect;

use super::Context;
use super::support::view::Node;
use calls::{Calls, Dialect, Kind};
use conditional::{CONDITIONALS, ConditionalExpect, JestConditionalInTest};
use expect_expect::ExpectExpect;
use jest_tests::JestTests;
use serde_json::Value as Json;
use titles::IdenticalTitle;
use valid_expect::ValidExpect;

pub const RULES: [&str; 5] = [
    "vitest/expect-expect",
    "vitest/no-conditional-expect",
    "vitest/no-conditional-in-test",
    "vitest/no-identical-title",
    "vitest/valid-expect",
];

/// The five parity rules in the order of `RULES`, then the jest-only rules of `jest_tests`.
pub const JEST_RULES: [&str; 9] = [
    "jest/expect-expect",
    "jest/no-conditional-expect",
    "jest/no-conditional-in-test",
    "jest/no-identical-title",
    "jest/valid-expect",
    "jest/no-focused-tests",
    "jest/no-disabled-tests",
    "jest/no-commented-out-tests",
    "jest/no-mocks-import",
];

/// Where a finding goes: a node's range, or a place the rule works out from columns.
pub enum Place {
    Range(u32, u32),
    /// `valid-expect`'s point after the callee of `expect(...)`, on the line `expect` starts on.
    AfterCallee(u32, u32),
    /// From the start of one argument to the end of another, less one column for jest and plus one for vitest.
    PastEnd(u32, u32),
}

pub type Found = Vec<(&'static str, Place, String)>;

fn collect_bindings<'v>(pattern: Option<Node<'v>>, found: &mut Vec<Node<'v>>) {
    let Some(pattern) = pattern else { return };
    match pattern.kind() {
        "Identifier" => found.push(pattern),
        "ObjectPattern" => pattern.nodes("properties").into_iter().for_each(|property| collect_bindings(Some(property), found)),
        "Property" => collect_bindings(pattern.node("value"), found),
        "ArrayPattern" => pattern.list("elements").into_iter().for_each(|element| collect_bindings(element, found)),
        "RestElement" => collect_bindings(pattern.node("argument"), found),
        "AssignmentPattern" => collect_bindings(pattern.node("left"), found),
        "TSParameterProperty" => collect_bindings(pattern.node("parameter"), found),
        _ => {}
    }
}

/// `getTestCallExpressionsFromDeclaredVariables(getDeclaredVariables(declaration))`: the test calls that use the
/// function's name or one of its parameters as an argument or callee.
pub fn test_calls_of_function<'v>(declaration: Node<'v>, calls: &mut Calls<'_, '_, 'v>) -> Vec<Node<'v>> {
    let scopes = calls.scopes();
    let mut names = Vec::new();
    collect_bindings(declaration.node("id"), &mut names);
    for parameter in declaration.nodes("params") {
        collect_bindings(Some(parameter), &mut names);
    }
    let mut found = Vec::new();
    for name in names {
        let Some(symbol) = scopes.declared_named(name) else { continue };
        for reference in scopes.references(symbol) {
            if let Some(call) = reference.identifier.parent().filter(|parent| parent.is("CallExpression"))
                && calls.is(call, &[Kind::Test])
            {
                found.push(call);
            }
        }
    }
    found
}

fn options(context: &Context, rule: &str) -> Option<Vec<Json>> {
    match serde_json::from_str(context.setting(&format!("{rule}.options"))?).ok()? {
        Json::Array(list) => Some(list),
        _ => None,
    }
}

struct Walk<'c, 's, 'a, 'v> {
    calls: Calls<'s, 'a, 'v>,
    found: &'c mut Found,
    expect_expect: Option<ExpectExpect<'v>>,
    conditional: Option<ConditionalExpect>,
    in_test: bool,
    jest_in_test: Option<JestConditionalInTest>,
    titles: Option<IdenticalTitle>,
    valid: Option<ValidExpect<'v>>,
    jest_tests: Option<JestTests>,
}

impl<'v> Walk<'_, '_, '_, 'v> {
    fn enter(&mut self, node: Node<'v>) {
        match node.kind() {
            "CallExpression" => {
                if let Some(rule) = &mut self.expect_expect {
                    rule.call(node, &mut self.calls);
                }
                if let Some(rule) = &mut self.jest_in_test {
                    rule.call(node, &mut self.calls);
                }
                if let Some(rule) = &mut self.conditional {
                    rule.call(node, &mut self.calls, self.found);
                }
                if let Some(rule) = &mut self.titles {
                    rule.call(node, &mut self.calls, self.found);
                }
                if let Some(rule) = &mut self.valid {
                    rule.call(node, &mut self.calls, self.found);
                }
                if let Some(rule) = &self.jest_tests {
                    rule.call(node, &mut self.calls, self.found);
                }
            }
            "ImportDeclaration" | "ImportExpression" => {
                if let Some(rule) = &self.jest_tests {
                    rule.import(node, self.found);
                }
            }
            "FunctionDeclaration" => {
                if let Some(rule) = &mut self.conditional {
                    rule.function(node, &mut self.calls);
                }
            }
            _ => {}
        }
        if node.is("IfStatement") && self.in_test {
            conditional::if_in_test(node, &mut self.calls, self.found);
        }
        if CONDITIONALS.contains(&node.kind()) && let Some(rule) = &mut self.conditional {
            rule.enter_conditional();
        }
        if let Some(rule) = &self.jest_in_test {
            rule.conditional(node, self.found);
        }
    }

    fn exit(&mut self, node: Node<'v>) {
        if node.is("CallExpression") {
            if let Some(rule) = &mut self.conditional {
                rule.exit_call(node, &mut self.calls);
            }
            if let Some(rule) = &mut self.titles {
                rule.exit_call(node, &mut self.calls);
            }
            if let Some(rule) = &mut self.jest_in_test {
                rule.exit_call(node, &mut self.calls);
            }
        }
        if CONDITIONALS.contains(&node.kind()) && let Some(rule) = &mut self.conditional {
            rule.exit_conditional();
        }
    }

    /// ESLint's traversal: its visitor keys follow the source, so children go in source order (`children` sorts them by
    /// field name, which would put a call's arguments before its callee).
    fn visit(&mut self, node: Node<'v>) {
        self.enter(node);
        let mut children = node.children();
        children.sort_by_key(Node::start);
        for child in children {
            self.visit(child);
        }
        self.exit(node);
    }
}

pub fn check(context: &mut Context) {
    run(context, Dialect::Vitest);
    run(context, Dialect::Jest);
}

/// One walk for the selected rules of one plugin.
fn run(context: &mut Context, dialect: Dialect) {
    let Some((view, scopes)) = context.estree else { return };
    let rules: &[&'static str] = if dialect == Dialect::Jest { &JEST_RULES } else { &RULES };
    let on = |rule: &str| context.selected.contains(&rule);
    let given = |rule: &'static str| if on(rule) { options(context, rule) } else { None };
    let jest = dialect == Dialect::Jest;
    let jest_only: Vec<&str> = if jest { JEST_RULES[5..].iter().copied().filter(|rule| given(*rule).is_some()).collect() } else { Vec::new() };
    let mut found = Found::new();
    let mut walk = Walk {
        calls: Calls::new(scopes, dialect),
        found: &mut found,
        expect_expect: given(rules[0]).and_then(|list| ExpectExpect::new(&list, dialect, rules[0])),
        conditional: given(rules[1]).map(|list| ConditionalExpect::new(&list, dialect, rules[1])),
        in_test: !jest && given(rules[2]).is_some(),
        jest_in_test: given(rules[2]).filter(|_| jest).map(|list| JestConditionalInTest::new(&list, rules[2])),
        titles: given(rules[3]).map(|_| IdenticalTitle::new(dialect, rules[3])),
        valid: given(rules[4]).map(|list| ValidExpect::new(&list, dialect, rules[4])),
        jest_tests: JestTests::new(&jest_only),
    };
    let commented = jest_only.contains(&jest_tests::COMMENTED);
    if walk.expect_expect.is_none() && walk.conditional.is_none() && !walk.in_test && walk.jest_in_test.is_none() && walk.titles.is_none() && walk.valid.is_none() && walk.jest_tests.is_none() && !commented {
        return;
    }
    walk.visit(view.program());
    if let Some(rule) = &walk.expect_expect {
        rule.exit_program(walk.found);
    }
    if let Some(rule) = &walk.valid {
        rule.exit_program(walk.found);
    }
    if commented {
        for comment in context.file.program.comments.iter().filter(|comment| jest_tests::has_tests(context.text(comment.content_span()))) {
            found.push((jest_tests::COMMENTED, Place::Range(comment.span.start, comment.span.end), "Do not comment out tests".to_string()));
        }
    }
    for (rule, place, message) in found {
        match place {
            Place::Range(start, end) => context.report_range(rule, start, Some(end), message),
            Place::AfterCallee(expect, callee) => {
                let (line, _) = context.place(expect);
                let (_, column) = context.place(callee);
                context.report_between(rule, (line, column), (line, column + 1), message);
            }
            Place::PastEnd(start, end) => {
                let (line, column) = context.place(end);
                let end_column = if jest { column - 1 } else { column + 1 };
                context.report_between(rule, context.place(start), (line, end_column), message);
            }
        }
    }
}
