//! What the routes of a file declare about auth, for the convention that `no-route-without-auth` follows:
//! `h:<framework>` for a handler, `a:` when it asks for auth, `p:` when it is public, `s:<framework>:<shape>` for each
//! shape and `sp:` for the shape of a public one, each with `#<n>` for the handler. `g:nest` says that the file guards
//! the whole application.
use super::nest::nest_handlers;
use super::routes::{middleware_name, routes};
use super::shapes::is_auth_name;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::rules::writes::imports::imported_bindings;

const MAX_HANDLERS_PER_FILE: usize = 400;

struct Handler {
    shapes: Vec<String>,
    is_auth: bool,
    is_public: bool,
}

fn handler_evidence(framework: &str, handlers: Vec<Handler>) -> Vec<String> {
    let mut found = Vec::new();
    for (index, handler) in handlers.into_iter().take(MAX_HANDLERS_PER_FILE).enumerate() {
        let at = format!("#{}", index + 1);
        found.push(format!("h:{framework}{at}"));
        found.extend(handler.is_auth.then(|| format!("a:{framework}{at}")));
        found.extend(handler.is_public.then(|| format!("p:{framework}{at}")));
        for (place, shape) in handler.shapes.iter().enumerate() {
            if handler.shapes[..place].contains(shape) {
                continue;
            }
            found.push(format!("s:{framework}:{shape}{at}"));
            found.extend(handler.is_public.then(|| format!("sp:{framework}:{shape}{at}")));
        }
    }
    found
}

fn named_call<'v>(node: Node<'v>, name: &str) -> Option<Node<'v>> {
    let callee = node.node("callee").filter(|_| node.is("CallExpression"))?;
    let named = callee.is("MemberExpression") && name_of(callee.node("property")).as_deref() == Some(name);
    callee.node("object").filter(|_| named)
}

/// `consumer.apply(<auth middleware>).exclude(...).forRoutes(...)`.
fn applies_auth_middleware(node: Node) -> bool {
    let Some(mut target) = named_call(node, "forRoutes") else {
        return false;
    };
    while let Some(excluded) = named_call(target, "exclude") {
        target = excluded;
    }
    named_call(target, "apply").is_some()
        && target
            .nodes("arguments")
            .into_iter()
            .any(|argument| is_auth_name(middleware_name(argument).as_deref()))
}

fn guards_application(node: Node) -> bool {
    let is_token = node.is("Identifier") && node.name().as_deref() == Some("APP_GUARD");
    let sets_guards = node.is("MemberExpression")
        && !node.flag("computed")
        && name_of(node.node("property")).as_deref() == Some("useGlobalGuards");
    is_token || sets_guards || applies_auth_middleware(node)
}

pub fn evidence(view: &View) -> Vec<String> {
    let bindings = imported_bindings(view.program());
    let nest = nest_handlers(view, &bindings).into_iter().map(|handler| Handler {
        shapes: handler.shapes,
        is_auth: handler.is_auth,
        is_public: handler.is_public,
    });
    let mut found = handler_evidence("nest", nest.collect());
    found.extend(view.nodes().any(guards_application).then(|| "g:nest".to_string()));
    let routes = routes(view, &bindings).into_iter().map(|route| Handler {
        is_auth: !route.shapes.is_empty(),
        shapes: route.shapes,
        is_public: route.is_public,
    });
    found.extend(handler_evidence("route", routes.collect()));
    found
}
