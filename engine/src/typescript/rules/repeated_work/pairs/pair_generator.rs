//! `no-pair-generator-per-cell`: a generator that builds a new array or object for every cell of a nested loop, to
//! drive a table fill or scan. Ported from `no-pair-generator-per-cell.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::some_node;
use crate::typescript::rules::repeated_work::{code_nodes, plain};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const RULE: &str = "no-pair-generator-per-cell";
const LOOPS: &[&str] = &[
    "ForOfStatement",
    "ForInStatement",
    "ForStatement",
    "WhileStatement",
    "DoWhileStatement",
];

fn loop_depth(node: Node, boundary: Node) -> usize {
    let mut depth = 0;
    for ancestor in node.ancestors() {
        if ancestor == boundary {
            return depth;
        }
        depth += usize::from(LOOPS.contains(&ancestor.kind()));
    }
    depth
}

fn built_pair(generator: Node<'_>) -> Option<Node<'_>> {
    let body = generator.node("body")?;
    code_nodes(body).into_iter().find_map(|node| {
        let argument = node
            .node("argument")
            .filter(|_| node.is("YieldExpression") && !node.flag("delegate"))?;
        let builds = matches!(plain(argument).kind(), "ArrayExpression" | "ObjectExpression");
        (builds && loop_depth(node, generator) >= 2).then_some(argument)
    })
}

fn generator_of<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Option<Node<'s>> {
    let callee = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("Identifier"))?;
    let found = defs(scopes, callee);
    let [definition] = found.as_slice() else { return None };
    let value = if definition.node.is("VariableDeclarator") {
        definition.node.node("init")?
    } else {
        definition.node
    };
    (matches!(value.kind(), "FunctionDeclaration" | "FunctionExpression") && value.flag("generator")).then_some(value)
}

fn destructured_names(left: Node) -> Vec<String> {
    let Some(pattern) = Some(left)
        .filter(|left| left.is("VariableDeclaration"))
        .and_then(|left| left.nodes("declarations").into_iter().next())
        .and_then(|declarator| declarator.node("id"))
        .filter(|pattern| pattern.is("ArrayPattern") || pattern.is("ObjectPattern"))
    else {
        return Vec::new();
    };
    let mut names = Vec::new();
    some_node(pattern, &mut |node| {
        if node.is("Identifier") {
            names.extend(node.name().map(Cow::into_owned));
        }
        false
    });
    names
}

fn indexes_with(body: Node, names: &[String]) -> bool {
    some_node(body, &mut |node| {
        node.is("MemberExpression")
            && node.flag("computed")
            && node.node("property").is_some_and(|property| {
                some_node(property, &mut |part| {
                    part.is("Identifier")
                        && part
                            .name()
                            .is_some_and(|name| names.iter().any(|known| known.as_str() == name))
                })
            })
    })
}

fn exits_early(body: Node) -> bool {
    some_node(body, &mut |node| {
        node.is("BreakStatement") || node.is("ReturnStatement")
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("ForOfStatement")) {
        let (Some(right), Some(left), Some(body)) = (node.node("right"), node.node("left"), node.node("body")) else {
            continue;
        };
        let Some(pair) = generator_of(scopes, right).and_then(built_pair) else {
            continue;
        };
        let names = destructured_names(left);
        if names.is_empty() || !indexes_with(body, &names) || exits_early(body) {
            continue;
        }
        let shape = if pair.is("ArrayExpression") {
            "[a, b]"
        } else {
            "{ a, b }"
        };
        let message = format!(
            "This generator builds a new `{shape}` for every cell of a nested loop. Loop over the two lists directly."
        );
        found.push((right, message));
    }
    for (right, message) in found {
        context.report_range(RULE, right.start(), Some(right.end()), message);
    }
}
