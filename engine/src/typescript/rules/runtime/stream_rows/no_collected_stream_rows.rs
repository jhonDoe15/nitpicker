//! `no-collected-stream-rows`: every item of a stream, generator or cursor pushed into one array that is used only
//! after the loop. Ported from `no-collected-stream-rows.mts`.
use super::sources::{is_array_literal, is_stream_source, unwrapped};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::catch_names::{defs_of, variable_references};
use crate::typescript::rules::runtime::walk::{name_of, walk};
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::{DefKind, Reference};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::HashMap;

const RULE: &str = "no-collected-stream-rows";
const FUNCTIONS: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];
const BREAK_TARGETS: &[&str] = &[
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "SwitchStatement",
];
const APPENDS: &[&str] = &["push", "unshift"];
const DRAINS: &[&str] = &["splice", "pop", "shift"];
const ASSEMBLERS: &[&str] = &["concat", "join"];
const ASSEMBLER_TYPES: &[&str] = &["Blob", "Buffer", "File", "Uint8Array"];

fn message(name: &str) -> String {
    format!(
        "`{name}` collects every item of this stream, generator or cursor and is used only after the loop, so the whole result is held in memory at once, which is what streaming avoids and what runs out of memory on a large input. Flush a fixed-size batch inside the loop (`if (batch.length >= 500) {{ await save(batch.splice(0)); }}`) and the rest once after it. An exception fits only for a source that always stays small."
    )
}

/// `memberCall`: the plain member an identifier is the object of, its name and the call it is the callee of.
struct MemberUse<'v> {
    name: Option<String>,
    member: Node<'v>,
    call: Option<Node<'v>>,
}

fn member_call(identifier: Node) -> Option<MemberUse> {
    let member = identifier.parent().filter(|member| {
        member.is("MemberExpression") && member.node("object") == Some(identifier) && !member.flag("computed")
    })?;
    let call = member
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(member));
    Some(MemberUse {
        name: name_of(member.node("property")),
        member,
        call,
    })
}

fn own_loop_code(node: Node, lp: Node) -> bool {
    node.ancestors()
        .take_while(|ancestor| *ancestor != lp)
        .all(|ancestor| !FUNCTIONS.contains(&ancestor.kind()))
}

fn exits_loop(statement: Node, lp: Node) -> bool {
    if statement.is("ReturnStatement") {
        return true;
    }
    let target = statement
        .ancestors()
        .find(|ancestor| BREAK_TARGETS.contains(&ancestor.kind()));
    statement.node("label").is_some() || target == Some(lp)
}

fn exits_early(lp: Node) -> bool {
    let Some(body) = lp.node("body") else { return false };
    walk(body, |_| false)
        .into_iter()
        .filter(|node| node.is("ReturnStatement") || node.is("BreakStatement"))
        .any(|statement| own_loop_code(statement, lp) && exits_loop(statement, lp))
}

fn is_spread_append(identifier: Node, name: &str) -> bool {
    let value = identifier
        .parent()
        .filter(|assignment| assignment.is("AssignmentExpression"))
        .and_then(|assignment| assignment.node("right"))
        .map(unwrapped);
    value.is_some_and(|value| {
        value.is("ArrayExpression")
            && value.list("elements").into_iter().flatten().any(|element| {
                element.is("SpreadElement")
                    && element
                        .node("argument")
                        .map(unwrapped)
                        .and_then(|argument| name_of(Some(argument)))
                        .as_deref()
                        == Some(name)
            })
    })
}

fn is_drain(reference: &Reference, name: &str) -> bool {
    let identifier = reference.identifier;
    if reference.write {
        return !is_spread_append(identifier, name);
    }
    let Some(usage) = member_call(identifier) else {
        return false;
    };
    if usage.call.is_some() {
        return DRAINS.contains(&usage.name.unwrap_or_default().as_str());
    }
    let assigned = usage.member.parent().is_some_and(|assignment| {
        assignment.is("AssignmentExpression") && assignment.node("left") == Some(usage.member)
    });
    usage.name.as_deref() == Some("length") && assigned
}

fn assembles_bytes(identifier: Node) -> bool {
    if let Some(usage) = member_call(identifier)
        && usage.call.is_some()
        && ASSEMBLERS.contains(&usage.name.unwrap_or_default().as_str())
    {
        return true;
    }
    let Some(call) = identifier
        .parent()
        .filter(|call| call.is("CallExpression") || call.is("NewExpression"))
    else {
        return false;
    };
    if !call
        .list("arguments")
        .iter()
        .any(|argument| *argument == Some(identifier))
    {
        return false;
    }
    let Some(callee) = call.node("callee").map(unwrapped) else {
        return false;
    };
    let owner = if callee.is("MemberExpression") {
        callee.node("object").map(unwrapped)
    } else {
        Some(callee)
    };
    owner
        .filter(|owner| owner.is("Identifier"))
        .and_then(|owner| name_of(Some(owner)))
        .is_some_and(|name| ASSEMBLER_TYPES.contains(&name.as_str()))
}

/// `collectedArray`: whether the array an append in the loop fills is only read after the loop.
fn collects<'v>(env: Env<'_, '_, 'v>, lp: Node<'v>, identifier: Node<'v>, symbol: SymbolId) -> bool {
    let definitions = defs(env.scopes, identifier);
    let Some(definition) = definitions
        .first()
        .filter(|definition| definition.kind == DefKind::Variable)
    else {
        return false;
    };
    if lp.contains(definition.node) || !is_array_literal(definition.node.node("init")) {
        return false;
    }
    let initial: Vec<Node> = defs_of(env.scopes, symbol)
        .into_iter()
        .filter(|definition| definition.kind == DefKind::Variable)
        .map(|definition| definition.name)
        .collect();
    let references: Vec<Reference> = variable_references(env, lp, symbol)
        .into_iter()
        .filter(|reference| !(reference.write && initial.contains(&reference.identifier)))
        .collect();
    let name = identifier.name().map(|name| name.into_owned()).unwrap_or_default();
    let in_loop = references.iter().filter(|reference| lp.contains(reference.identifier));
    let after: Vec<&Reference> = references
        .iter()
        .filter(|reference| reference.identifier.start() > lp.end())
        .collect();
    if in_loop.into_iter().any(|reference| is_drain(reference, &name)) || after.is_empty() {
        return false;
    }
    !after.iter().any(|reference| assembles_bytes(reference.identifier))
}

fn appends(identifier: Node) -> bool {
    member_call(identifier).is_some_and(|usage| usage.name.is_some_and(|name| APPENDS.contains(&name.as_str())))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    for lp in view
        .nodes()
        .filter(|node| node.is("ForOfStatement") && node.flag("await"))
    {
        let (Some(right), Some(body)) = (lp.node("right"), lp.node("body")) else {
            continue;
        };
        if !is_stream_source(scopes, right) || exits_early(lp) {
            continue;
        }
        let mut verdicts: HashMap<SymbolId, bool> = HashMap::new();
        for identifier in walk(body, |_| false).into_iter().filter(|node| node.is("Identifier")) {
            if !appends(identifier) || !own_loop_code(identifier, lp) {
                continue;
            }
            let Some(symbol) = variable_of(scopes, identifier) else {
                continue;
            };
            if verdicts.contains_key(&symbol) {
                continue;
            }
            let collected = collects(env, lp, identifier, symbol);
            verdicts.insert(symbol, collected);
            if collected {
                found.push((
                    identifier.start(),
                    identifier.end(),
                    message(&identifier.name().unwrap_or_default()),
                ));
            }
        }
    }
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
