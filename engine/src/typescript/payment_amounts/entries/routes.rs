use super::finder::Finder;
use super::{Kind, Route, function_of, wrapped};
use crate::typescript::value_flow::{Function, segments};
use oxc_ast::ast::{Argument, CallExpression, Expression};

const ROUTING: [&str; 6] = ["get", "post", "put", "patch", "delete", "all"];

impl<'a> Finder<'_, 'a> {
    pub(super) fn call(&mut self, call: &'a CallExpression<'a>) {
        let arguments: Vec<&'a Expression<'a>> = call.arguments.iter().filter_map(Argument::as_expression).collect();
        if let Expression::Identifier(name) = &call.callee
            && matches!(
                name.name.as_str(),
                "defineEventHandler" | "eventHandler" | "defineCachedEventHandler"
            )
            && let Some(function) = arguments.first().and_then(|first| function_of(first))
        {
            self.add(function, Kind::Event, call.node_id.get());
            return;
        }
        let Some(member) = call.callee.as_member_expression() else {
            return;
        };
        let Some(method) = member.static_property_name().and_then(oxc_str::JSStr::as_str) else {
            return;
        };
        let mut chain = Vec::new();
        segments(member.object(), &mut chain);
        let inputs = inputs_of(member.object());
        if matches!(method, "mutation" | "query" | "subscription")
            && (!inputs.is_empty() || chain.iter().any(|one| one.ends_with("rocedure")))
        {
            if let Some(function) = arguments.first().and_then(|first| function_of(first)) {
                let handler = self.add(function, Kind::Procedure, call.node_id.get());
                handler.schemas.extend(inputs);
                handler.gates.extend(std::iter::once(member.object()));
            }
            return;
        }
        self.route(call, method, &chain, member.object(), &arguments);
    }

    fn route(
        &mut self,
        call: &'a CallExpression<'a>,
        method: &str,
        chain: &[String],
        object: &'a Expression<'a>,
        arguments: &[&'a Expression<'a>],
    ) {
        let router = chain.first().cloned().unwrap_or_default();
        let literal = |expression: &Expression| match expression {
            Expression::StringLiteral(text) => text.value.as_str().map(String::from),
            _ => None,
        };
        if method == "use" {
            let path = arguments.first().and_then(|first| literal(first));
            let skipped = usize::from(path.is_some());
            let gates = arguments.iter().skip(skipped).copied().collect();
            let module = self.module;
            self.found.mounts.push(Route {
                module,
                router,
                path,
                gates,
                target: None,
                inline: None,
                mounted: Vec::new(),
            });
            return;
        }
        if !ROUTING.contains(&method) {
            return;
        }
        let routed = route_path(object);
        let path = arguments.first().and_then(|first| literal(first));
        let skipped = usize::from(path.is_some());
        let Some(path) = path.or(routed).filter(|path| path.starts_with('/') || path == "*") else {
            return;
        };
        let Some((last, before)) = arguments[skipped..].split_last() else {
            return;
        };
        let mut gates: Vec<&'a Expression<'a>> = before.to_vec();
        let function = wrapped(last, &mut gates);
        if let Some(function) = function {
            self.add(function, Kind::Request, call.node_id.get());
        }
        let target = function.is_none().then_some(*last);
        let module = self.module;
        let inline = function.map(Function::span);
        self.found.routes.push(Route {
            module,
            router,
            path: Some(path),
            gates,
            target,
            inline,
            mounted: Vec::new(),
        });
    }
}

fn route_path(object: &Expression) -> Option<String> {
    let Expression::CallExpression(call) = object else {
        return None;
    };
    let member = call.callee.as_member_expression()?;
    match (
        member.static_property_name().and_then(oxc_str::JSStr::as_str),
        call.arguments.first(),
    ) {
        (Some("route"), Some(Argument::StringLiteral(path))) => path.value.as_str().map(String::from),
        _ => route_path(member.object()),
    }
}

pub(super) fn inputs_of<'a>(object: &'a Expression<'a>) -> Vec<&'a Expression<'a>> {
    let mut found = Vec::new();
    let mut at = object;
    while let Expression::CallExpression(call) = at {
        let Some(member) = call.callee.as_member_expression() else {
            break;
        };
        let named = member.static_property_name().and_then(oxc_str::JSStr::as_str);
        if matches!(named, Some("input" | "schema" | "inputSchema")) {
            found.extend(call.arguments.first().and_then(Argument::as_expression));
        }
        at = member.object();
    }
    found
}
