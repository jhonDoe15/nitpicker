//! expect-expect: a test with no assertion in it, reported at the end of the file.
use super::calls::{Calls, Dialect, Kind, node_name};
use super::{Found, Place, test_calls_of_function};
use crate::typescript::js_regex::JsRegex;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::{accessor, is_named};
use serde_json::Value as Json;

pub struct ExpectExpect<'v> {
    rule: &'static str,
    dialect: Dialect,
    assertions: Vec<JsRegex>,
    extra_blocks: Vec<String>,
    unchecked: Vec<Node<'v>>,
}

fn strings(given: Option<&Json>) -> Option<Vec<String>> {
    Some(
        given?
            .as_array()?
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_string)
            .collect(),
    )
}

/// `buildPatternRegexp`: `*` for a word, `**` for any dotted run, matched from the start up to a dot or the end.
fn pattern(name: &str) -> Option<JsRegex> {
    let parts: Vec<String> = name
        .split('.')
        .map(|part| {
            if part == "**" {
                "[_a-z\\d\\.]*".to_string()
            } else {
                part.replace('*', "[a-z\\d]*")
            }
        })
        .collect();
    JsRegex::new(&format!("^{}(\\.|$)", parts.join("\\.")), "ui")
}

impl<'v> ExpectExpect<'v> {
    /// `None` when a pattern is no regular expression, where ESLint's rule throws. The default assertion names are
    /// `expect` and `assert` for vitest and `expect` for jest.
    pub fn new(options: &[Json], dialect: Dialect, rule: &'static str) -> Option<Self> {
        let given = options.first();
        let default: &[&str] = if dialect == Dialect::Jest {
            &["expect"]
        } else {
            &["expect", "assert"]
        };
        let names = strings(given.and_then(|given| given.get("assertFunctionNames")))
            .unwrap_or_else(|| default.iter().map(|name| name.to_string()).collect());
        let assertions = names.iter().map(|name| pattern(name)).collect::<Option<Vec<_>>>()?;
        let extra_blocks =
            strings(given.and_then(|given| given.get("additionalTestBlockFunctions"))).unwrap_or_default();
        Some(ExpectExpect {
            rule,
            dialect,
            assertions,
            extra_blocks,
            unchecked: Vec::new(),
        })
    }

    /// `checkCallExpression`: the outermost unchecked test around an assertion is checked.
    fn check_nodes(&mut self, nodes: &[Node<'v>], calls: &mut Calls<'_, '_, 'v>) {
        for node in nodes {
            let index = if node.is("CallExpression") {
                self.unchecked.iter().position(|call| call == node)
            } else {
                None
            };
            if node.is("FunctionDeclaration") {
                let tests = test_calls_of_function(*node, calls);
                self.check_nodes(&tests, calls);
            }
            if let Some(index) = index {
                self.unchecked.remove(index);
                break;
            }
        }
    }

    pub fn call(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        let Some(callee) = node.node("callee") else { return };
        if self.dialect == Dialect::Vitest {
            if is_named(Some(callee), "bench") {
                return;
            }
            let property = callee
                .node("property")
                .filter(|property| callee.is("MemberExpression") && property.is("Identifier"));
            if property
                .and_then(|property| property.name())
                .is_some_and(|name| matches!(name.as_ref(), "skip" | "extend" | "scoped"))
            {
                return;
            }
        }
        let name = node_name(node).unwrap_or_default();
        if calls.is(node, &[Kind::Test]) || self.extra_blocks.contains(&name) {
            if callee.is("MemberExpression") && accessor(callee.node("property")).as_deref() == Some("todo") {
                return;
            }
            self.unchecked.push(node);
        } else {
            let units: Vec<u16> = name.encode_utf16().collect();
            if self
                .assertions
                .iter()
                .any(|assertion| assertion.test(&units) == Some(true))
            {
                let mut ancestors: Vec<Node> = node.ancestors().collect();
                ancestors.reverse();
                self.check_nodes(&ancestors, calls);
            }
        }
    }

    pub fn exit_program(&self, found: &mut Found) {
        for call in &self.unchecked {
            if let Some(callee) = call.node("callee") {
                found.push((
                    self.rule,
                    Place::Range(callee.start(), callee.end()),
                    "Test has no assertions".to_string(),
                ));
            }
        }
    }
}
