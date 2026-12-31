//! `untested-round-trip`: exported inverse pairs (`encodeX`/`decodeX`, `toJson`/`fromJson` methods). Whether a test
//! runs one on the output of the other is the caller's question (`untested-pair`), asked with the project root and
//! both names, unless a test named like the file answers it (`tested`).
mod tested;
#[cfg(test)]
mod tests;

use crate::round_trip_names::{Member, Pair, round_trip_pairs};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const RULE: &str = "untested-round-trip";
const ROOT: &str = "untested-round-trip.root";
const ASSERTION_FORMS: [&str; 3] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];

struct Found<'v> {
    node: Node<'v>,
    is_static: bool,
}

fn unwrapped(node: Node) -> Node {
    nodes::unwrap(node, &ASSERTION_FORMS)
}

fn member<'v>(context: &Context, node: Node<'v>, is_static: bool) -> Option<Member<Found<'v>>> {
    Some(Member {
        name: node.name()?.into_owned(),
        line: context.file.lines.line(node.start()),
        value: Found { node, is_static },
    })
}

fn functions_of<'v>(context: &Context, statement: Node<'v>) -> Vec<Member<Found<'v>>> {
    if statement.is("FunctionDeclaration") {
        return statement
            .node("id")
            .and_then(|id| member(context, id, true))
            .into_iter()
            .collect();
    }
    if !statement.is("VariableDeclaration") {
        return Vec::new();
    }
    statement
        .nodes("declarations")
        .into_iter()
        .filter(|declarator| {
            declarator.node("id").is_some_and(|id| id.is("Identifier"))
                && declarator.node("init").is_some_and(|init| {
                    matches!(unwrapped(init).kind(), "ArrowFunctionExpression" | "FunctionExpression")
                })
        })
        .filter_map(|declarator| declarator.node("id").and_then(|id| member(context, id, true)))
        .collect()
}

fn is_public_method(node: Node) -> bool {
    node.is("MethodDefinition")
        && node.text("kind").as_deref() == Some("method")
        && !node.flag("computed")
        && node.node("key").is_some_and(|key| key.is("Identifier"))
        && !matches!(node.text("accessibility").as_deref(), Some("private" | "protected"))
        && node.node("value").is_some_and(|value| value.node("body").is_some())
}

fn methods_of<'v>(context: &Context, class: Node<'v>) -> Vec<Member<Found<'v>>> {
    let members = class.node("body").map_or_default(|body| body.nodes("body"));
    members
        .into_iter()
        .filter(|method| is_public_method(*method))
        .filter_map(|method| member(context, method.node("key")?, method.flag("static")))
        .collect()
}

fn listed_names(program: Node) -> Vec<String> {
    program
        .nodes("body")
        .into_iter()
        .filter(|statement| statement.is("ExportNamedDeclaration") && statement.node("source").is_none())
        .flat_map(|statement| statement.nodes("specifiers"))
        .filter_map(|specifier| {
            specifier
                .node("local")
                .and_then(|local| local.name())
                .map(Cow::into_owned)
        })
        .collect()
}

fn exported_declarations(program: Node<'_>) -> Vec<(Node<'_>, bool)> {
    program
        .nodes("body")
        .into_iter()
        .filter_map(|statement| {
            if statement.is("ExportNamedDeclaration") {
                statement.node("declaration").map(|declaration| (declaration, true))
            } else {
                Some((statement, false))
            }
        })
        .collect()
}

fn call(owner: Option<&str>, member: &Member<Found>, argument: &str) -> String {
    match owner {
        Some(_) if !member.value.is_static => format!("{argument}.{}()", member.name),
        _ => format!("{}({argument})", shown(owner, member)),
    }
}

fn shown(owner: Option<&str>, member: &Member<Found>) -> String {
    owner.map_or_else(|| member.name.clone(), |owner| format!("{owner}.{}", member.name))
}

fn message(owner: Option<&str>, pair: &Pair<Found>) -> String {
    let example = format!(
        "expect({}).toEqual(value)",
        call(owner, pair.outer, &call(owner, pair.inner, "value"))
    );
    format!(
        "{} and {} turn values into each other, and no test runs one on the output of the other, so a field that one of them drops or garbles goes unnoticed. Add a test that calls both on the same value: {example}, with values that need escaping or mapping (quotes, newlines, non-ASCII, empty and absent fields).",
        shown(owner, pair.earlier),
        shown(owner, pair.later)
    )
}

pub fn untested_round_trip(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let program = view.program();
    let listed = listed_names(program);
    let keep = |name: &str, exported: bool| exported || listed.iter().any(|known| known == name);
    let entries = exported_declarations(program);
    let functions: Vec<Member<Found>> = entries
        .iter()
        .flat_map(|(declaration, exported)| {
            functions_of(context, *declaration)
                .into_iter()
                .filter(move |found| keep(&found.name, *exported))
        })
        .collect();
    let classes: Vec<(Node, String)> = entries
        .iter()
        .filter(|(declaration, _)| declaration.is("ClassDeclaration"))
        .filter_map(|(declaration, exported)| {
            let name = declaration.node("id")?.name()?.into_owned();
            keep(&name, *exported).then_some((*declaration, name))
        })
        .collect();
    let class_members: Vec<(String, Vec<Member<Found>>)> = classes
        .into_iter()
        .map(|(class, owner)| (owner, methods_of(context, class)))
        .collect();
    let mut reports = Vec::new();
    for pair in round_trip_pairs(&functions) {
        reports.push((
            pair.later.value.node,
            message(None, &pair),
            pair.earlier.name.clone(),
            pair.later.name.clone(),
        ));
    }
    for (owner, members) in &class_members {
        for pair in round_trip_pairs(members) {
            reports.push((
                pair.later.value.node,
                message(Some(owner), &pair),
                pair.earlier.name.clone(),
                pair.later.name.clone(),
            ));
        }
    }
    let root = context.setting(ROOT).unwrap_or(".").to_string();
    let tests = tested::TestsBeside::of(context, &root);
    for (node, text, earlier, later) in reports {
        if tests.as_ref().is_some_and(|tests| tests.run_both([&earlier, &later])) {
            continue;
        }
        let question = serde_json::json!([root, earlier, later]).to_string();
        context.report_when(
            RULE,
            node.start(),
            Some(node.end()),
            text,
            vec![("untested-pair".to_string(), question)],
        );
    }
}
