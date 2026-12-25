//! `no-undefined-only-env-check`: an environment variable tested only for `undefined`, which counts an empty value
//! as set, and outside composition roots a `??` or destructuring default that keeps an empty value.
use super::env_reads::{EnvReads, bare, key_name};
use super::{first_argument, is_null_literal, string_value};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::composition_root::is_composition_root;
use crate::typescript::rules::support::nodes::name_or_empty;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-undefined-only-env-check";
const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];
const OWN_CHECKS: [&str; 2] = ["hasOwn", "hasOwnProperty"];
const TRIMS: [&str; 3] = ["trim", "trimStart", "trimEnd"];

fn operator(node: Node) -> String {
    node.text("operator")
        .map(|operator| operator.into_owned())
        .unwrap_or_default()
}

fn is_absent(node: Node) -> bool {
    let plain = bare(node);
    (plain.is("Identifier") && plain.name().as_deref() == Some("undefined"))
        || is_null_literal(plain)
        || (plain.is("UnaryExpression") && operator(plain) == "void")
}

fn is_harmless_fallback(node: Node) -> bool {
    string_value(Some(node)).as_deref() == Some("") || is_absent(node)
}

fn joins_conditions(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        (node.is("LogicalExpression") && matches!(operator(node).as_str(), "&&" | "||"))
            || (node.is("UnaryExpression") && operator(node) == "!")
    })
}

fn condition_root(node: Node) -> Node {
    std::iter::once(node)
        .chain(node.ancestors())
        .find(|current| !joins_conditions(current.parent()))
        .unwrap_or(node)
}

fn leaves_of(root: Node) -> Vec<Node> {
    let mut pending = vec![root];
    let mut leaves = Vec::new();
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        if current.is("LogicalExpression") && matches!(operator(current).as_str(), "&&" | "||") {
            pending.extend(current.node("left").into_iter().chain(current.node("right")));
        } else if current.is("UnaryExpression") && operator(current) == "!" {
            pending.extend(current.node("argument"));
        } else {
            leaves.push(current);
        }
    }
    leaves
}

fn trimmed_value(node: Node) -> Option<Node> {
    let plain = bare(node);
    let callee = plain
        .node("callee")
        .filter(|callee| plain.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))?;
    TRIMS
        .contains(&name_or_empty(callee.node("property")).as_str())
        .then(|| callee.node("object"))
        .flatten()
}

fn untrimmed(node: Node) -> Node {
    let mut current = node;
    while let Some(next) = trimmed_value(current) {
        current = next;
    }
    bare(current)
}

struct Check<'r, 'a, 'v, 's> {
    env: &'r EnvReads<'a, 'v, 's>,
}

impl<'v> Check<'_, '_, 'v, '_> {
    fn typeof_subject(&self, node: Node<'v>) -> Option<String> {
        let plain = bare(node);
        if plain.is("UnaryExpression") && operator(plain) == "typeof" {
            plain.node("argument").and_then(|argument| self.env.subject(argument))
        } else {
            None
        }
    }

    fn compared_subject(&self, node: Node<'v>) -> Option<String> {
        let sides: Vec<Node> = node.node("left").into_iter().chain(node.node("right")).collect();
        let absent = sides.iter().copied().find(|side| is_absent(*side));
        let other = sides.iter().copied().find(|side| Some(*side) != absent);
        if let (Some(_), Some(other)) = (absent, other) {
            return self.env.subject(other);
        }
        let typeof_side = sides.iter().copied().find(|side| self.typeof_subject(*side).is_some());
        let text = sides.iter().copied().find(|side| Some(*side) != typeof_side);
        let typeof_side = typeof_side.filter(|_| string_value(text).as_deref() == Some("undefined"))?;
        self.typeof_subject(typeof_side)
    }

    fn own_check_subject(&self, node: Node<'v>) -> Option<String> {
        let callee = node
            .node("callee")
            .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
        let method = name_or_empty(callee.node("property"));
        if !OWN_CHECKS.contains(&method.as_str()) {
            return None;
        }
        let arguments = node.list("arguments");
        let first = first_argument(node);
        let second = arguments.get(1).copied().flatten();
        if callee
            .node("object")
            .is_some_and(|object| self.env.is_env_object(object))
            && method == "hasOwnProperty"
        {
            return string_value(first);
        }
        if first.is_some_and(|first| self.env.is_env_object(first)) {
            string_value(second)
        } else {
            None
        }
    }

    fn measured_subject(&self, node: Node<'v>) -> Option<String> {
        self.env.subject(untrimmed(node))
    }

    fn length_subject(&self, node: Node<'v>) -> Option<String> {
        let plain = bare(node);
        let length = plain.is("MemberExpression")
            && !plain.flag("computed")
            && name_or_empty(plain.node("property")) == "length";
        if length {
            plain.node("object").and_then(|object| self.measured_subject(object))
        } else {
            None
        }
    }

    fn comparison_subject(&self, node: Node<'v>) -> Option<String> {
        let sides: Vec<Node> = node.node("left").into_iter().chain(node.node("right")).collect();
        if let Some(empty) = sides
            .iter()
            .copied()
            .find(|side| string_value(Some(*side)).as_deref() == Some(""))
        {
            return sides
                .iter()
                .copied()
                .find(|side| *side != empty)
                .and_then(|other| self.measured_subject(other));
        }
        sides.iter().find_map(|side| self.length_subject(*side))
    }

    fn emptiness_subject(&self, leaf: Node<'v>) -> Option<String> {
        let plain = bare(leaf);
        let callee = plain.node("callee").filter(|_| plain.is("CallExpression"));
        if let Some(callee) = callee.filter(|callee| callee.is("Identifier")) {
            let argument = first_argument(plain);
            return if name_or_empty(Some(callee)) == "Boolean" {
                argument.and_then(|argument| self.env.subject(argument))
            } else {
                None
            };
        }
        let receiver = callee
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(|callee| callee.node("object"))
            .and_then(|object| self.measured_subject(object));
        if receiver.is_some() {
            return receiver;
        }
        if plain.is("BinaryExpression") {
            return self.comparison_subject(plain);
        }
        self.length_subject(plain).or_else(|| self.env.subject(plain))
    }

    fn tests_emptiness(&self, node: Node<'v>, subject: &str) -> bool {
        leaves_of(condition_root(node))
            .into_iter()
            .any(|leaf| leaf != node && self.emptiness_subject(leaf).as_deref() == Some(subject))
    }
}

fn message(id: &str, name: &str) -> String {
    if id == "undefinedOnly" {
        format!(
            "Test `{name}` for a value, not only for `undefined`: `{name}=` gives `''`, which passes this check, so the feature turns on with nothing to use. Write `if (!process.env.{name})`, add an `=== ''` test to the same condition, or parse the environment with a schema that rejects empty strings (`z.string().min(1)`). An exception fits only when an empty value is a real setting here."
        )
    } else {
        format!(
            "Write `process.env.{name} || fallback`: `{name}=` gives `''`, which `??` and a destructuring default keep, so the fallback is skipped. A schema that rejects empty strings (`z.string().min(1)`) works too. An exception fits only when an empty value is a real setting here."
        )
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let root = is_composition_root(context, RULE);
    let env = EnvReads { scopes };
    let check = Check { env: &env };
    let mut found: Vec<(u32, u32, String)> = Vec::new();
    let mut report = |node: Node, subject: Option<String>, id: &str| {
        let Some(subject) = subject else { return };
        if id != "undefinedOnly" || !check.tests_emptiness(node, &subject) {
            found.push((node.start(), node.end(), message(id, &subject)));
        }
    };
    for node in view.nodes() {
        match node.kind() {
            "BinaryExpression" if EQUALITY.contains(&operator(node).as_str()) => {
                report(node, check.compared_subject(node), "undefinedOnly")
            }
            "BinaryExpression"
                if operator(node) == "in" && node.node("right").is_some_and(|right| env.is_env_object(right)) =>
            {
                report(node, string_value(node.node("left")), "undefinedOnly");
            }
            "CallExpression" => report(node, check.own_check_subject(node), "undefinedOnly"),
            "LogicalExpression" | "AssignmentExpression" if operator(node) == "??" || operator(node) == "??=" => {
                let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
                    continue;
                };
                let logical = node.is("LogicalExpression") == (operator(node) == "??");
                if logical && !(is_harmless_fallback(right) || root) {
                    report(node, env.subject(left), "nullishFallback");
                }
            }
            "VariableDeclarator" if !root => {
                let pattern = node.node("id").filter(|id| id.is("ObjectPattern"));
                let Some(pattern) = pattern.filter(|_| node.node("init").is_some_and(|init| env.is_env_object(init)))
                else {
                    continue;
                };
                for property in pattern.nodes("properties") {
                    let value = property
                        .node("value")
                        .filter(|value| property.is("Property") && value.is("AssignmentPattern"));
                    if value
                        .and_then(|value| value.node("right"))
                        .is_some_and(|right| !is_harmless_fallback(right))
                    {
                        report(
                            property,
                            key_name(property.flag("computed"), property.node("key")),
                            "nullishFallback",
                        );
                    }
                }
            }
            _ => {}
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
