//! A call to a query hook, the item data its key holds, and the reasons it may not cost one request per row.
mod options;
mod reach;

use super::find::Module;
use super::value::{Env, Value, eval, identifies, key_name};
use options::{holds, property};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
pub use reach::sent_by_project;

const REACT_QUERY: [&str; 2] = ["@tanstack/react-query", "react-query"];
const QUERY_HOOKS: [&str; 4] = [
    "useQuery",
    "useSuspenseQuery",
    "useInfiniteQuery",
    "useSuspenseInfiniteQuery",
];
const SWR: [&str; 2] = ["swr", "swr/immutable"];
/// Options whose values are not part of what is asked for.
const NOT_ASKED: [&str; 8] = [
    "enabled",
    "select",
    "staleTime",
    "gcTime",
    "onSuccess",
    "onError",
    "meta",
    "refetchInterval",
];

pub fn is_query_hook(module: Module, name: &str) -> bool {
    module.import(name).is_some_and(|(source, imported)| {
        REACT_QUERY.contains(&source) && QUERY_HOOKS.contains(&imported)
            || SWR.contains(&source) && imported == "default"
    })
}

fn asked(env: &Env, options: &ObjectExpression) -> Value {
    if let Some(key) = property(options, "queryKey") {
        return eval(env, key);
    }
    let parts = options.properties.iter().filter_map(|each| match each {
        ObjectPropertyKind::ObjectProperty(found) => {
            let skipped = key_name(&found.key).is_some_and(|name| NOT_ASKED.contains(&name));
            (!skipped).then_some(&found.value)
        }
        ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
    });
    let item = parts.filter_map(|part| eval(env, part).item).next();
    Value {
        item,
        ..Value::default()
    }
}

/// What a request is read from: the key, the function and the spread options, and every positional argument.
fn sent_from<'b, 'a>(arguments: &[&'b Expression<'a>]) -> Vec<&'b Expression<'a>> {
    let mut from = Vec::new();
    for argument in arguments {
        let Expression::ObjectExpression(options) = argument.get_inner_expression() else {
            from.push(*argument);
            continue;
        };
        from.extend(options.properties.iter().filter_map(|each| match each {
            ObjectPropertyKind::ObjectProperty(found) => {
                let asks = matches!(key_name(&found.key), Some("queryKey" | "queryFn"));
                asks.then_some(&found.value)
            }
            ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
        }));
    }
    from
}

/// The path of the item data the hook call asks with, when it asks once for each row, and whether the call itself
/// shows that the request goes to the project's server; a wrapper takes that from its caller.
pub fn requested(module: Module, env: &Env, call: &CallExpression) -> Option<(String, bool)> {
    let arguments: Vec<&Expression> = call.arguments.iter().filter_map(Argument::as_expression).collect();
    let value = match arguments.first()?.get_inner_expression() {
        Expression::ObjectExpression(object) => asked(env, object),
        first => eval(env, first),
    };
    let path = value.item.filter(|path| identifies(path))?;
    let unfetched = matches!(arguments.get(1), Some(Expression::NullLiteral(_)));
    let held = unfetched || arguments.iter().any(|argument| holds(module, env, argument, &path, 0));
    (!held).then(|| (path, sent_by_project(module, &sent_from(&arguments))))
}
