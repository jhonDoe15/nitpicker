//! `react-x/no-leaked-conditional-rendering`: the left side of a `&&` in JSX whose type may hold a value React
//! renders (`0`, `NaN`, an empty string before React 18), as @eslint-react's rule finds it.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::truthiness::variants::constituents;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags as flags;
use std::cell::RefCell;
use std::collections::HashSet;

pub const RULE: &str = "react-x/no-leaked-conditional-rendering";
const STRINGS_RENDER: &str = "react-x/no-leaked-conditional-rendering.strings-allowed";
const TYPE_EXPRESSIONS: &[&str] = &["TSAsExpression", "TSTypeAssertion", "TSNonNullExpression", "TSSatisfiesExpression", "TSInstantiationExpression"];
const OBJECT_MASK: u32 = flags::NULL
    | flags::UNDEFINED
    | flags::VOID_LIKE
    | flags::BOOLEAN_LIKE
    | flags::STRING_LIKE
    | flags::NUMBER_LIKE
    | flags::BIG_INT_LIKE
    | flags::TYPE_PARAMETER
    | flags::ANY
    | flags::UNKNOWN
    | flags::NEVER;

#[derive(PartialEq, Clone, Copy)]
enum Variant {
    Allowed,
    Leaks,
}

fn has(part: &Type, wanted: u32) -> bool {
    part.flags & wanted != 0
}

fn literal_number(part: &Type) -> Option<f64> {
    has(part, flags::NUMBER_LITERAL).then(|| part.value.as_ref().and_then(serde_json::Value::as_f64)).flatten()
}

fn literal_string(part: &Type) -> Option<&str> {
    has(part, flags::STRING_LITERAL).then(|| part.value.as_ref().and_then(serde_json::Value::as_str)).flatten()
}

/// The base-10 digits of a bigint literal, as the compiler gives them.
fn bigint_digits(part: &Type) -> Option<String> {
    if !has(part, flags::BIG_INT_LITERAL) {
        return None;
    }
    let value = part.value.as_ref()?;
    value["base10Value"].as_str().or_else(|| value.as_str()).map(|digits| digits.trim_end_matches('n').to_string())
}

fn grouped(parts: &[&Type], truthy: impl Fn(&Type) -> bool, falsy: impl Fn(&Type) -> bool) -> &'static str {
    if parts.iter().all(|part| truthy(part)) {
        "truthy"
    } else if parts.iter().all(|part| falsy(part)) {
        "falsy"
    } else {
        "plain"
    }
}

/// `getTypeVariants`, reduced to whether every variant is one the rule lets through.
fn verdict(parts: &[Type], strings_allowed: bool) -> Variant {
    let leaks = |leak: bool| if leak { Variant::Leaks } else { Variant::Allowed };
    if parts.iter().any(|part| has(part, flags::UNKNOWN)) {
        return Variant::Leaks;
    }
    let strings: Vec<&Type> = parts.iter().filter(|part| has(part, flags::STRING_LIKE)).collect();
    if !strings.is_empty() {
        let kind = grouped(&strings, |part| literal_string(part).is_some_and(|text| !text.is_empty()), |part| literal_string(part) == Some(""));
        if kind != "truthy" && !strings_allowed {
            return Variant::Leaks;
        }
    }
    let bigints: Vec<&Type> = parts.iter().filter(|part| has(part, flags::BIG_INT_LIKE)).collect();
    if !bigints.is_empty() && grouped(&bigints, |part| bigint_digits(part).is_some_and(|digits| digits != "0"), |part| bigint_digits(part).as_deref() == Some("0")) != "truthy" {
        return Variant::Leaks;
    }
    let numbers: Vec<&Type> = parts.iter().filter(|part| has(part, flags::NUMBER_LIKE)).collect();
    let number_kind = grouped(&numbers, |part| literal_number(part).is_some_and(|number| number != 0.0), |part| literal_number(part) == Some(0.0));
    if !numbers.is_empty() && number_kind != "truthy" {
        return Variant::Leaks;
    }
    leaks(parts.iter().any(|part| has(part, flags::NEVER)))
}

struct Rule<'c, 'a, 's> {
    types: &'c RefCell<Types>,
    scopes: &'c Scopes<'a, 's>,
    text: &'c str,
    strings_allowed: bool,
}

impl Rule<'_, '_, '_> {
    fn leaks(&self, left: Node) -> Option<bool> {
        let mut types = self.types.borrow_mut();
        let found = types.type_at(left.start(), left.end());
        let Some(found) = found else {
            types.refuse("no type for the left side of a && in JSX");
            return None;
        };
        let found = types.base_constraint(&found).unwrap_or(found);
        let parts = constituents(&mut types, &found);
        Some(verdict(&parts, self.strings_allowed) == Variant::Leaks)
    }

    fn is_nan(&self, left: Node) -> bool {
        let named = left.is("Identifier") && left.name().as_deref() == Some("NaN");
        let literal = left.is("Literal") && matches!(left.get("value"), Value::Text(..)) && left.text("value").as_deref() == Some("NaN");
        let quasis = left.nodes("quasis");
        let template = left.is("TemplateLiteral")
            && left.nodes("expressions").is_empty()
            && quasis.len() == 1
            && quasis[0].node("value").and_then(|value| value.text("cooked")).as_deref() == Some("NaN");
        named || literal || template
    }

    fn visit(&self, node: Option<Node>, seen: &mut HashSet<String>) -> Option<(u32, u32)> {
        let node = node?;
        if node.is("JSXExpressionContainer") {
            return self.visit(node.node("expression"), seen);
        }
        if node.kind().starts_with("JSX") {
            return None;
        }
        if TYPE_EXPRESSIONS.contains(&node.kind()) {
            return self.visit(node.node("expression"), seen);
        }
        if node.is("LogicalExpression") && node.text("operator").as_deref() == Some("&&") {
            let left = node.node("left")?;
            if left.is("UnaryExpression") && left.text("operator").as_deref() == Some("!") {
                return self.visit(node.node("right"), seen);
            }
            if self.is_nan(left) {
                return Some((left.start(), left.end()));
            }
            return match self.leaks(left)? {
                false => self.visit(node.node("right"), seen),
                true => Some((left.start(), left.end())),
            };
        }
        if node.is("ConditionalExpression") {
            return self.visit(node.node("consequent"), seen).or_else(|| self.visit(node.node("alternate"), seen));
        }
        if node.is("Identifier") {
            let name = node.name()?.into_owned();
            if !seen.insert(name) {
                return None;
            }
            let symbol = self.scopes.variable_named(node)?;
            let definition = self.scopes.defs(symbol).into_iter().next()?;
            let init = definition.node.node("init").filter(|init| !init.is("VariableDeclaration"))?;
            return self.visit(Some(init), seen);
        }
        None
    }
}

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else { return };
    let text = context.file.text;
    if !text.contains("&&") {
        return;
    }
    let strings_allowed = context.setting(STRINGS_RENDER) != Some("false");
    let rule = Rule { types, scopes, text, strings_allowed };
    let mut found = Vec::new();
    for container in view.nodes().filter(|node| node.is("JSXExpressionContainer")) {
        if let Some(left) = rule.visit(Some(container), &mut HashSet::new()) {
            found.push(left);
        }
        if types.borrow().refused.is_some() {
            return;
        }
    }
    for (start, end) in found {
        let value = &rule.text[start as usize..end as usize];
        let message = format!("Potential leaked value {value} that might cause unintentionally rendered values or rendering crashes.");
        context.report_range(RULE, start, Some(end), message);
    }
}
