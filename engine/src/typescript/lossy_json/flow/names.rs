//! What the name of a call says it does with a value: store it as text, or turn it into the real thing.
use crate::typescript::lossy_json::project::{File, declared};
use crate::typescript::support::words::words;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;

/// Words of functions that turn a parsed value into the declared one.
const REVIVES: [&str; 25] = [
    "revive",
    "reviver",
    "hydrate",
    "rehydrate",
    "deserialize",
    "deserialise",
    "convert",
    "normalize",
    "normalise",
    "transform",
    "restore",
    "coerce",
    "migrate",
    "decode",
    "parse",
    "unserialize",
    "cast",
    "instance",
    "from",
    "dates",
    "date",
    "validate",
    "dayjs",
    "moment",
    "iso",
];
/// Those that change the value they are given when their result is thrown away.
const MUTATES: [&str; 9] = [
    "revive",
    "hydrate",
    "rehydrate",
    "convert",
    "normalize",
    "normalise",
    "transform",
    "restore",
    "dates",
];
/// Last words of functions that parse something smaller or do something else.
const OTHERS: [&str; 6] = ["int", "float", "uri", "component", "entries", "async"];
const DATE_LIBRARIES: [&str; 4] = ["date-fns", "dayjs", "moment", "luxon"];
const TEXT: [&str; 8] = [
    "String",
    "Boolean",
    "BigInt",
    "encodeURIComponent",
    "encodeURI",
    "parseFloat",
    "parseInt",
    "fetch",
];
const LOGS: [&str; 5] = ["log", "info", "warn", "error", "debug"];
const CLIENTS: [&str; 2] = ["PrismaClient", "Repository"];

pub fn is_revival(file: &File, name: &str, owner: Option<&Expression>) -> bool {
    let library = file.module.import(owner.and_then(root).unwrap_or(name));
    let reads_text = |source: &str| is_date_library(source) || source == "superjson" || source == "devalue";
    if library.is_some_and(|(source, _)| reads_text(source)) {
        return true;
    }
    let words = words(name);
    let other = words.last().is_some_and(|last| OTHERS.contains(&last.as_str()));
    !other && words.iter().any(|word| REVIVES.contains(&word.as_str()))
}

pub fn is_date_library(source: &str) -> bool {
    DATE_LIBRARIES.iter().any(|known| source.starts_with(known))
}

pub fn mutates(name: &str) -> bool {
    words(name).iter().any(|word| MUTATES.contains(&word.as_str()))
}

fn root<'b>(expression: &'b Expression<'b>) -> Option<&'b str> {
    match expression.get_inner_expression() {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::StaticMemberExpression(member) => root(&member.object),
        Expression::CallExpression(call) => root(&call.callee),
        _ => None,
    }
}

/// A database client that takes a date as text: Prisma, a Mongoose model or a TypeORM repository.
fn is_database(file: &File, name: &str) -> bool {
    let made = declared(file, name, &mut |file, found| {
        let typed = found.written().map(|written| file.nodes.text(written.span()));
        if typed.is_some_and(|text| text.starts_with("Repository")) {
            return true;
        }
        match found.value().map(Expression::get_inner_expression) {
            Some(Expression::NewExpression(made)) => root(&made.callee).is_some_and(|class| CLIENTS.contains(&class)),
            Some(Expression::CallExpression(call)) => root(&call.callee).is_some_and(|called| {
                called == "model"
                    && file
                        .module
                        .import(called)
                        .is_some_and(|(source, _)| source == "mongoose")
                    || called == "mongoose"
            }),
            _ => false,
        }
    });
    made.unwrap_or_else(|| {
        file.nodes.semantic.scoping().symbol_ids().any(|symbol| {
            file.nodes.semantic.scoping().symbol_name(symbol) == name && {
                let declaration = file.nodes.semantic.scoping().symbol_declaration(symbol);
                let span = oxc_span::GetSpan::span(&file.nodes.semantic.nodes().kind(declaration));
                file.nodes.text(span).contains("Repository<")
            }
        })
    })
}

/// The value only becomes text, is logged, or goes to something that reads the text itself.
pub fn is_stored_as_text(file: &File, call: &CallExpression, name: &str, owner: Option<&Expression>) -> bool {
    let Some(owner) = owner else {
        return TEXT.contains(&name);
    };
    let root = root(owner).unwrap_or_default();
    match (root, name) {
        ("JSON", "stringify") | ("Date", "parse") => true,
        ("console" | "logger" | "log", name) => LOGS.contains(&name),
        (_, "json" | "send") => !call.arguments.is_empty(),
        ("localStorage" | "sessionStorage", "setItem") => true,
        _ => {
            let client = crate::typescript::lossy_json::reads::clients::is_client(file, root);
            client && matches!(name, "post" | "put" | "patch") || is_database(file, root)
        }
    }
}
