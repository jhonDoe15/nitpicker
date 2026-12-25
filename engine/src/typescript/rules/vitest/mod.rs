//! The @vitest/eslint-plugin 1.6.27 rules (MIT) the preset enables whose oxlint ports report differently, ported:
//! expect-expect, no-conditional-expect, no-conditional-in-test, no-identical-title, valid-expect and no-focused-tests
//! (`focused`, whose oxlint port takes no options and reports other calls). The same five parity rules
//! of eslint-plugin-jest 29.17.0 (MIT) run on the same walk with the jest call parser (`Dialect::Jest`), and so do four
//! jest rules whose oxlint ports word their messages differently (`jest_tests`). One walk with
//! ESLint's enter and exit order serves all of them, and four more jest rules that oxlint words differently too:
//! valid-title and valid-describe-callback (`jest_calls`), no-standalone-expect (`standalone`) and
//! valid-expect-in-promise (`floating`). Options come per file as the JSON setting `<plugin>/<rule>.options`
//! (`vitest/expect-expect.options`, `jest/expect-expect.options`), the rule's options array; a file without it does not
//! run the rule. The preset's `node-test` and `mocha` namespaces run eslint-plugin-jest's structure rules with
//! `settings.jest.globalPackage` set to `node:test` and `mocha`; the same walk runs them for those namespaces with the
//! matching `Runner` (`calls::NODE_TEST`, `calls::MOCHA`), whose package the call parser resolves imports against. No
//! other value of the plugins' settings is read: a configuration that sets one keeps the rules on the plugin.
mod calls;
mod conditional;
mod expect_expect;
mod floating;
mod focused;
mod jest_calls;
mod jest_tests;
mod standalone;
mod titles;
mod valid_expect;

use super::Context;
use super::support::fixes::{Edit, Fixes};
use super::support::view::Node;
use calls::{Calls, Dialect, Kind, Runner};
use conditional::{CONDITIONALS, ConditionalExpect, JestConditionalInTest};
use expect_expect::ExpectExpect;
use floating::FloatingPromise;
use jest_calls::JestCalls;
use jest_tests::JestTests;
use serde_json::Value as Json;
use standalone::Standalone;
use titles::IdenticalTitle;
use valid_expect::ValidExpect;

pub const RULES: [&str; 6] = [
    "vitest/expect-expect",
    "vitest/no-conditional-expect",
    "vitest/no-conditional-in-test",
    "vitest/no-identical-title",
    "vitest/valid-expect",
    "vitest/no-focused-tests",
];

/// The five parity rules in the order of `RULES`, then the jest-only rules of `jest_tests`.
pub const JEST_RULES: [&str; 13] = [
    "jest/expect-expect",
    "jest/no-conditional-expect",
    "jest/no-conditional-in-test",
    "jest/no-identical-title",
    "jest/valid-expect",
    "jest/no-focused-tests",
    "jest/no-disabled-tests",
    "jest/no-commented-out-tests",
    "jest/no-mocks-import",
    "jest/valid-title",
    "jest/valid-describe-callback",
    "jest/no-standalone-expect",
    "jest/valid-expect-in-promise",
];

/// The rules of `JEST_RULES` the preset runs in its `node-test` and `mocha` namespaces (`STRUCTURE_RULES` of
/// `runner-rules.mts`), under the jest names the walk knows them by.
const STRUCTURE_RULES: [&str; 11] = [
    "jest/expect-expect",
    "jest/no-commented-out-tests",
    "jest/no-conditional-expect",
    "jest/no-conditional-in-test",
    "jest/no-disabled-tests",
    "jest/no-focused-tests",
    "jest/no-identical-title",
    "jest/no-standalone-expect",
    "jest/valid-describe-callback",
    "jest/valid-expect-in-promise",
    "jest/valid-title",
];

pub const NODE_TEST_RULES: [&str; 11] = [
    "node-test/expect-expect",
    "node-test/no-commented-out-tests",
    "node-test/no-conditional-expect",
    "node-test/no-conditional-in-test",
    "node-test/no-disabled-tests",
    "node-test/no-focused-tests",
    "node-test/no-identical-title",
    "node-test/no-standalone-expect",
    "node-test/valid-describe-callback",
    "node-test/valid-expect-in-promise",
    "node-test/valid-title",
];

pub const MOCHA_RULES: [&str; 11] = [
    "mocha/expect-expect",
    "mocha/no-commented-out-tests",
    "mocha/no-conditional-expect",
    "mocha/no-conditional-in-test",
    "mocha/no-disabled-tests",
    "mocha/no-focused-tests",
    "mocha/no-identical-title",
    "mocha/no-standalone-expect",
    "mocha/valid-describe-callback",
    "mocha/valid-expect-in-promise",
    "mocha/valid-title",
];

/// The id a rule of the walk has in the runner's namespace: `jest/valid-title` is `node-test/valid-title` there.
fn rule_id(runner: Runner, rule: &str) -> String {
    match rule.split_once('/') {
        Some((_, name)) => format!("{}/{name}", runner.namespace),
        None => rule.to_string(),
    }
}

/// Where a finding goes: a node's range, or a place the rule works out from columns.
pub enum Place {
    Range(u32, u32),
    /// `valid-expect`'s point after the callee of `expect(...)`, on the line `expect` starts on.
    AfterCallee(u32, u32),
    /// From the start of one argument to the end of another, less one column for jest and plus one for vitest.
    PastEnd(u32, u32),
    /// A node's range, with the text the rule's fix puts in its place.
    Fix(u32, u32, String),
}

pub type Found = Vec<(&'static str, Place, String)>;

fn collect_bindings<'v>(pattern: Option<Node<'v>>, found: &mut Vec<Node<'v>>) {
    let Some(pattern) = pattern else { return };
    match pattern.kind() {
        "Identifier" => found.push(pattern),
        "ObjectPattern" => pattern
            .nodes("properties")
            .into_iter()
            .for_each(|property| collect_bindings(Some(property), found)),
        "Property" => collect_bindings(pattern.node("value"), found),
        "ArrayPattern" => pattern
            .list("elements")
            .into_iter()
            .for_each(|element| collect_bindings(element, found)),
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
        let Some(symbol) = scopes.declared_named(name) else {
            continue;
        };
        for reference in scopes.references(symbol) {
            if let Some(call) = reference
                .identifier
                .parent()
                .filter(|parent| parent.is("CallExpression"))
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
    source: &'c str,
    expect_expect: Option<ExpectExpect<'v>>,
    conditional: Option<ConditionalExpect>,
    in_test: bool,
    jest_in_test: Option<JestConditionalInTest>,
    titles: Option<IdenticalTitle>,
    valid: Option<ValidExpect<'v>>,
    jest_tests: Option<JestTests>,
    jest_calls: Option<JestCalls>,
    standalone: Option<Standalone>,
    floating: Option<FloatingPromise>,
    focused: bool,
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
                if let Some(rule) = &self.jest_calls {
                    rule.call(node, &mut self.calls, self.source, self.found);
                }
                if let Some(rule) = &mut self.standalone {
                    rule.call(node, &mut self.calls, self.found);
                }
                if let Some(rule) = &mut self.floating {
                    rule.call(node, &mut self.calls);
                }
                if self.focused {
                    focused::call(node, &mut self.calls, self.found);
                }
            }
            "BlockStatement" => {
                if let Some(rule) = &mut self.standalone {
                    rule.block(node, &mut self.calls);
                }
            }
            "ArrowFunctionExpression" => {
                if let Some(rule) = &mut self.standalone {
                    rule.arrow(node);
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
        if CONDITIONALS.contains(&node.kind())
            && let Some(rule) = &mut self.conditional
        {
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
            if let Some(rule) = &mut self.standalone {
                rule.exit_call(node, &mut self.calls);
            }
            if let Some(rule) = &mut self.floating {
                rule.exit_call(node, &mut self.calls, self.found);
            }
        }
        if let Some(rule) = &mut self.standalone {
            match node.kind() {
                "BlockStatement" => rule.exit_block(node, &mut self.calls),
                "ArrowFunctionExpression" => rule.exit_arrow(),
                _ => {}
            }
        }
        if CONDITIONALS.contains(&node.kind())
            && let Some(rule) = &mut self.conditional
        {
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
    for runner in [calls::VITEST, calls::JEST, calls::NODE_TEST, calls::MOCHA] {
        run(context, runner);
    }
}

/// One walk for the selected rules of one plugin namespace. Rules go by their `vitest/` and `jest/` names inside the
/// walk and by the namespace's ids in the selection, the options and the reports. The `node-test` and `mocha`
/// namespaces have only the structure rules.
fn run(context: &mut Context, runner: Runner) {
    let Some((view, scopes)) = context.estree else { return };
    let dialect = runner.dialect;
    let rules: &[&'static str] = if dialect == Dialect::Jest { &JEST_RULES } else { &RULES };
    let structure_only = runner != calls::JEST && dialect == Dialect::Jest;
    let on = |rule: &str| context.selected.contains(&rule_id(runner, rule).as_str());
    let known = |rule: &str| !structure_only || STRUCTURE_RULES.contains(&rule);
    let given = |rule: &'static str| {
        if known(rule) && on(rule) {
            options(context, &rule_id(runner, rule))
        } else {
            None
        }
    };
    let jest = dialect == Dialect::Jest;
    let jest_only: Vec<&str> = if jest {
        JEST_RULES[5..]
            .iter()
            .copied()
            .filter(|rule| given(*rule).is_some())
            .collect()
    } else {
        Vec::new()
    };
    let mut found = Found::new();
    let mut walk = Walk {
        calls: Calls::new(scopes, runner),
        found: &mut found,
        source: context.file.text,
        expect_expect: given(rules[0]).and_then(|list| ExpectExpect::new(&list, dialect, rules[0])),
        conditional: given(rules[1]).map(|list| ConditionalExpect::new(&list, dialect, rules[1])),
        in_test: !jest && given(rules[2]).is_some(),
        jest_in_test: given(rules[2])
            .filter(|_| jest)
            .map(|list| JestConditionalInTest::new(&list, rules[2])),
        titles: given(rules[3]).map(|_| IdenticalTitle::new(dialect, rules[3])),
        valid: given(rules[4]).map(|list| ValidExpect::new(&list, dialect, rules[4])),
        jest_tests: JestTests::new(&jest_only),
        jest_calls: JestCalls::new(&jest_only),
        standalone: jest_only.contains(&standalone::RULE).then(Standalone::default),
        floating: jest_only.contains(&floating::RULE).then(FloatingPromise::default),
        focused: !jest && given(rules[5]).is_some(),
    };
    let commented = jest_only.contains(&jest_tests::COMMENTED);
    let parity_idle =
        walk.expect_expect.is_none() && walk.conditional.is_none() && !walk.in_test && walk.jest_in_test.is_none();
    if parity_idle && walk.titles.is_none() && walk.valid.is_none() && jest_only.is_empty() && !walk.focused {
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
        for comment in context
            .file
            .program
            .comments
            .iter()
            .filter(|comment| jest_tests::has_tests(context.text(comment.content_span())))
        {
            found.push((
                jest_tests::COMMENTED,
                Place::Range(comment.span.start, comment.span.end),
                "Do not comment out tests".to_string(),
            ));
        }
    }
    for (rule, place, message) in found {
        let rule = &rule_id(runner, rule);
        match place {
            Place::Range(start, end) => context.report_range(rule, start, Some(end), message),
            Place::AfterCallee(expect, callee) => {
                let (line, _) = context.place(expect);
                let (_, column) = context.place(callee);
                context.report_between(rule, (line, column), (line, column + 1), message);
            }
            Place::Fix(start, end, text) => {
                context.report_fixing(
                    rule,
                    (start, Some(end)),
                    message,
                    &Fixes::fix(vec![Edit::replace(start, end, text)]),
                );
            }
            Place::PastEnd(start, end) => {
                let (line, column) = context.place(end);
                let end_column = if jest { column - 1 } else { column + 1 };
                context.report_between(rule, context.place(start), (line, end_column), message);
            }
        }
    }
}
