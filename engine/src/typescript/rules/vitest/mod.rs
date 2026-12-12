//! The @vitest/eslint-plugin 1.6.27 rules (MIT) the preset enables whose oxlint ports report differently, ported:
//! expect-expect, no-conditional-expect, no-conditional-in-test, no-identical-title and valid-expect. One walk with
//! ESLint's enter and exit order serves all of them. Options come per file as the JSON setting `vitest/<rule>.options`,
//! the rule's options array; a file without it does not run the rule. The plugin's `vitest` settings are not read: a
//! configuration that sets them keeps the rules on the plugin.
mod calls;
mod conditional;
mod expect_expect;
mod titles;
mod valid_expect;

use super::Context;
use super::support::view::Node;
use calls::{Calls, Kind};
use conditional::{CONDITIONALS, ConditionalExpect};
use expect_expect::ExpectExpect;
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

/// Where a finding goes: a node's range, or a place the rule works out from columns.
pub enum Place {
    Range(u32, u32),
    /// `valid-expect`'s point after the callee of `expect(...)`, on the line `expect` starts on.
    AfterCallee(u32, u32),
    /// From the start of one argument to one column past the end of another.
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
    titles: Option<IdenticalTitle>,
    valid: Option<ValidExpect<'v>>,
}

impl<'v> Walk<'_, '_, '_, 'v> {
    fn enter(&mut self, node: Node<'v>) {
        match node.kind() {
            "CallExpression" => {
                if let Some(rule) = &mut self.expect_expect {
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
    }

    fn exit(&mut self, node: Node<'v>) {
        if node.is("CallExpression") {
            if let Some(rule) = &mut self.conditional {
                rule.exit_call(node, &mut self.calls);
            }
            if let Some(rule) = &mut self.titles {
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
    let Some((view, scopes)) = context.estree else { return };
    let on = |rule: &str| context.selected.contains(&rule);
    let given = |rule: &str| if on(rule) { options(context, rule) } else { None };
    let mut found = Found::new();
    let mut walk = Walk {
        calls: Calls::new(scopes),
        found: &mut found,
        expect_expect: given(RULES[0]).and_then(|list| ExpectExpect::new(&list)),
        conditional: given(RULES[1]).map(|list| ConditionalExpect::new(&list)),
        in_test: given(RULES[2]).is_some(),
        titles: given(RULES[3]).map(|_| IdenticalTitle::new()),
        valid: given(RULES[4]).map(|list| ValidExpect::new(&list)),
    };
    if walk.expect_expect.is_none() && walk.conditional.is_none() && !walk.in_test && walk.titles.is_none() && walk.valid.is_none() {
        return;
    }
    walk.visit(view.program());
    if let Some(rule) = &walk.expect_expect {
        rule.exit_program(walk.found);
    }
    if let Some(rule) = &walk.valid {
        rule.exit_program(walk.found);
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
                context.report_between(rule, context.place(start), (line, column + 1), message);
            }
        }
    }
}
