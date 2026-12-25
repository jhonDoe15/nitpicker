//! prefer-web-first-assertions: an `expect` of a value read once from the page, which a retrying matcher reads instead.
use super::calls::Calls;
use super::string_value;
use crate::typescript::rules::browser_tests::Found;
use crate::typescript::rules::support::view::{Node, Value};

const RULE: &str = "playwright/prefer-web-first-assertions";
const HINT: &str = " It reads the page once, so the assertion fails when the page is still updating. Use the assertion \
that retries until it passes: `await expect(page.getByRole(...)).toBeVisible()`, \
`await expect(locator).toHaveText('42')`.";
const SUPPORTED_MATCHERS: [&str; 4] = ["toBe", "toEqual", "toBeTruthy", "toBeFalsy"];

struct Method {
    name: &'static str,
    matcher: &'static str,
    inverse: Option<&'static str>,
    boolean: bool,
    fixable: bool,
}

const fn method(name: &'static str, matcher: &'static str, inverse: Option<&'static str>, boolean: bool) -> Method {
    Method {
        name,
        matcher,
        inverse,
        boolean,
        fixable: true,
    }
}

const METHODS: [Method; 12] = [
    Method {
        name: "allInnerTexts",
        matcher: "toHaveText",
        inverse: None,
        boolean: false,
        fixable: false,
    },
    Method {
        name: "allTextContents",
        matcher: "toHaveText",
        inverse: None,
        boolean: false,
        fixable: false,
    },
    method("getAttribute", "toHaveAttribute", None, false),
    method("innerText", "toHaveText", None, false),
    method("inputValue", "toHaveValue", None, false),
    method("isChecked", "toBeChecked", None, true),
    method("isDisabled", "toBeDisabled", Some("toBeEnabled"), true),
    method("isEditable", "toBeEditable", None, true),
    method("isEnabled", "toBeEnabled", Some("toBeDisabled"), true),
    method("isHidden", "toBeHidden", Some("toBeVisible"), true),
    method("isVisible", "toBeVisible", Some("toBeHidden"), true),
    method("textContent", "toHaveText", None, false),
];

fn is_false(node: Option<&Node>) -> bool {
    node.is_some_and(|node| node.is("Literal") && node.get("value") == Value::Bool(false))
}

pub fn check<'v>(node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
    if !found.wants(RULE) {
        return;
    }
    let Some(parsed) = calls.parse(node).filter(|parsed| parsed.kind == "expect") else {
        return;
    };
    let Some(expect) = parsed.head.ancestors().find(|ancestor| ancestor.is("CallExpression")) else {
        return;
    };
    let first = expect.list("arguments").first().copied().flatten();
    let Some(argument) = calls.dereference(first) else {
        return;
    };
    let read = if argument.is("AwaitExpression") {
        argument.node("argument")
    } else {
        Some(argument)
    };
    let Some(read) = read.filter(|read| read.is("CallExpression")) else {
        return;
    };
    let Some(callee) = read.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return;
    };
    if !SUPPORTED_MATCHERS.contains(&parsed.matcher_name.as_str()) {
        return;
    }
    let name = string_value(callee.node("property"));
    let Some(config) = METHODS.iter().find(|config| config.name == name) else {
        return;
    };
    let not = parsed
        .modifiers
        .iter()
        .any(|modifier| string_value(Some(*modifier)) == "not");
    let falsy = config.boolean && (is_false(parsed.matcher_args.first()) || parsed.matcher_name == "toBeFalsy");
    let matcher = match config.inverse {
        Some(inverse) if not != falsy => inverse,
        _ => config.matcher,
    };
    if !config.fixable {
        let property = callee.node("property").expect("a member has a property");
        found.report(
            RULE,
            property,
            &format!("Replace {name}() with {}().", config.matcher),
            HINT,
        );
        return;
    }
    found.report(RULE, expect, &format!("Replace {name}() with {matcher}()."), HINT);
}
