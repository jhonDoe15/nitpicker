//! `react-no-unstable-hook-dependency`: an effect that acts lists a value a project hook builds anew on every
//! render, so it runs after every render.
mod acting;
mod freshness;
mod latch;
mod resolve;
mod returns;

use crate::typescript::rules::Context;
use crate::typescript::rules::react::{defs_of, hook_name, is_function, name_of};
use crate::typescript::rules::support::nodes::is_hook_name;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use freshness::{Kind, Want};

const RULE: &str = "react-no-unstable-hook-dependency";
const WITHOUT_COMPILER: &str = "without-react-compiler";
const EFFECT_HOOKS: [&str; 2] = ["useEffect", "useLayoutEffect"];

/// The part of the value `pattern` binds to `identifier`: the whole value, one property or one element.
fn wanted(pattern: Node, identifier: Node) -> Option<Want> {
    if pattern == identifier {
        return Some(Want::Whole);
    }
    if pattern.is("ArrayPattern") {
        let index = pattern
            .list("elements")
            .iter()
            .position(|element| *element == Some(identifier))?;
        return Some(Want::Index(index));
    }
    if !pattern.is("ObjectPattern") {
        return None;
    }
    let property = pattern.nodes("properties").into_iter().find(|property| {
        property.is("Property") && !property.flag("computed") && property.node("value") == Some(identifier)
    })?;
    Some(Want::Key(name_of(property.node("key"))?))
}

struct Fresh {
    hook: String,
    kind: Kind,
}

/// Whether the name is bound by an import or a top-level statement, not by the component or a function around it.
fn at_module_level(scopes: &Scopes, identifier: Node) -> bool {
    let top = |node: Node| {
        let mut around = node.ancestors().skip_while(|each| each.is("VariableDeclaration"));
        around.next().is_some_and(|each| {
            each.is("Program") || each.is("ExportNamedDeclaration") || each.is("ExportDefaultDeclaration")
        })
    };
    defs_of(scopes, identifier)
        .unwrap_or_default()
        .iter()
        .all(|definition| {
            let declared = matches!(definition.kind, DefKind::Variable | DefKind::FunctionName) && top(definition.node);
            definition.kind == DefKind::ImportBinding || declared
        })
}

fn built_each_render(context: &Context, scopes: &Scopes, dependency: Node) -> Option<Fresh> {
    let definitions = defs_of(scopes, dependency)?;
    let [definition] = definitions.as_slice() else {
        return None;
    };
    if definition.kind != DefKind::Variable {
        return None;
    }
    let declarator = definition.node;
    if declarator.parent().and_then(|list| list.text("kind")).as_deref() != Some("const") {
        return None;
    }
    let call = declarator.node("init").filter(|init| init.is("CallExpression"))?;
    let callee = call.node("callee").filter(|callee| callee.is("Identifier"))?;
    let hook = name_of(Some(callee)).filter(|name| is_hook_name(name))?;
    if !at_module_level(scopes, callee) {
        return None;
    }
    let want = wanted(declarator.node("id")?, definition.name)?;
    let kind = resolve::hook(context.file, &hook, &want)?;
    Some(Fresh { hook, kind })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let hook = call.node("callee").and_then(|callee| hook_name(scopes, callee));
        if !hook.is_some_and(|hook| EFFECT_HOOKS.contains(&hook.as_str())) {
            continue;
        }
        let arguments = call.list("arguments");
        let callback = arguments
            .first()
            .copied()
            .flatten()
            .filter(|callback| is_function(*callback));
        let listed = arguments
            .get(1)
            .copied()
            .flatten()
            .filter(|listed| listed.is("ArrayExpression"));
        let (Some(callback), Some(listed)) = (callback, listed) else {
            continue;
        };
        let acting = acting::action(scopes, callback).filter(|_| !latch::latched(scopes, callback));
        let Some(action) = acting else { continue };
        for dependency in listed
            .list("elements")
            .into_iter()
            .flatten()
            .filter(|each| each.is("Identifier"))
        {
            if let Some(fresh) = built_each_render(context, scopes, dependency) {
                let name = name_of(Some(dependency)).unwrap_or_default();
                let message = format!(
                    "`{}` returns a new {} on every render, so `{name}` changes every time and this effect, which \
                     calls `{action}`, runs after every render. Wrap the value in `{}` inside `{}`, or depend on \
                     the fields the effect reads.",
                    fresh.hook,
                    fresh.kind.noun(),
                    fresh.kind.stabiliser(),
                    fresh.hook,
                );
                found.push((dependency.start(), dependency.end(), message));
            }
        }
    }
    for (start, end, message) in found {
        context.report_when(
            RULE,
            start,
            Some(end),
            message,
            vec![(WITHOUT_COMPILER.to_string(), String::new())],
        );
    }
}
