//! A call to a query hook, the item data its key holds, and the reasons it may not cost one request per row.
mod reach;

use super::find::Module;
pub use reach::sent_by_project;
use super::value::{Env, Value, eval, key_name};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

const REACT_QUERY: [&str; 2] = ["@tanstack/react-query", "react-query"];
const QUERY_HOOKS: [&str; 4] = ["useQuery", "useSuspenseQuery", "useInfiniteQuery", "useSuspenseInfiniteQuery"];
const SWR: [&str; 2] = ["swr", "swr/immutable"];
/// Options whose presence means a row may start with its answer and send nothing.
const FILLED: [&str; 3] = ["initialData", "placeholderData", "fallbackData"];
/// Options whose values are not part of what is asked for.
const NOT_ASKED: [&str; 8] = [
    "enabled", "select", "staleTime", "gcTime", "onSuccess", "onError", "meta", "refetchInterval",
];
const IDENTIFIERS: [&str; 10] = ["Id", "Ids", "Uuid", "Slug", "Key", "Name", "Sha", "Email", "Url", "Handle"];

pub fn is_query_hook(module: Module, name: &str) -> bool {
    module.import(name).is_some_and(|(source, imported)| {
        REACT_QUERY.contains(&source) && QUERY_HOOKS.contains(&imported)
            || SWR.contains(&source) && imported == "default"
    })
}

/// Whether the field the data came from tells rows apart, unlike a kind or a status that many rows share.
pub fn identifies(path: &str) -> bool {
    let Some((_, field)) = path.rsplit_once('.') else { return true };
    let lower = field.to_ascii_lowercase();
    IDENTIFIERS.iter().any(|ending| {
        let whole = ending.to_ascii_lowercase();
        lower == whole || field.ends_with(ending) || field.ends_with(&format!("_{whole}"))
    })
}

fn property<'b, 'a>(object: &'b ObjectExpression<'a>, name: &str) -> Option<&'b Expression<'a>> {
    object.properties.iter().find_map(|each| match each {
        ObjectPropertyKind::ObjectProperty(found) if key_name(&found.key) == Some(name) => Some(&found.value),
        _ => None,
    })
}

/// Whether the options keep a row from asking until something outside the list's data says so.
fn held_back(env: &Env, options: &ObjectExpression, path: &str) -> bool {
    let waits = property(options, "enabled").is_some_and(|enabled| {
        let enabled = eval(env, enabled);
        let asked_for = |read: &String| read == path || read.starts_with(&format!("{path}."));
        enabled.other || !enabled.tests.iter().chain(&enabled.item).all(asked_for)
    });
    let skipped = property(options, "queryFn").is_some_and(|query| {
        let choice = query.get_inner_expression();
        matches!(choice, Expression::ConditionalExpression(choice) if eval(env, &choice.test).other)
    });
    waits || skipped || FILLED.iter().any(|name| property(options, name).is_some())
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
    Value { item, ..Value::default() }
}

/// The path of the item data the hook call asks with, when it asks once for each row, and whether the call itself
/// shows that the request goes to the project's server; a wrapper takes that from its caller.
pub fn requested(module: Module, env: &Env, call: &CallExpression) -> Option<(String, bool)> {
    let arguments: Vec<&Expression> = call.arguments.iter().filter_map(Argument::as_expression).collect();
    let objects = arguments.iter().filter_map(|each| match each.get_inner_expression() {
        Expression::ObjectExpression(object) => Some(object),
        _ => None,
    });
    let value = match arguments.first()?.get_inner_expression() {
        Expression::ObjectExpression(object) => asked(env, object),
        first => eval(env, first),
    };
    let path = value.item.filter(|path| identifies(path))?;
    let held = objects.into_iter().any(|object| held_back(env, object, &path));
    (!held).then(|| (path, sent_by_project(module, &arguments)))
}
