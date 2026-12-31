use super::handles::{Site, by_hand, committed, with_library};
use super::report::Findings;
use super::things::{At, Client, Env, Library, Source, Thing, World, first_binding};
use super::walk::{self, Transaction};
use crate::typescript::value_flow::Module;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use std::rc::Rc;

pub enum Callback<'a> {
    Given(&'a Expression<'a>),
    ByHand,
}

pub struct Opening<'a> {
    pub object: &'a Expression<'a>,
    pub method: &'a str,
    pub callback: Callback<'a>,
}

fn inline(expression: &Expression) -> bool {
    matches!(
        expression.get_inner_expression(),
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) | Expression::ArrayExpression(_)
    )
}

fn named(expression: &Expression) -> bool {
    matches!(
        expression.get_inner_expression(),
        Expression::Identifier(_) | Expression::StaticMemberExpression(_)
    )
}

fn before<'a>(expression: &'a Expression<'a>, name: &str) -> Option<&'a Expression<'a>> {
    let mut at = expression.get_inner_expression();
    loop {
        at = match at {
            Expression::CallExpression(call) => call.callee.get_inner_expression(),
            Expression::StaticMemberExpression(member) if member.property.name == name => {
                return Some(&member.object);
            }
            Expression::StaticMemberExpression(member) => member.object.get_inner_expression(),
            _ => return None,
        };
    }
}

pub fn opening<'a>(call: &'a CallExpression<'a>) -> Option<Opening<'a>> {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return None;
    };
    let method = member.property.name.as_str();
    let mut arguments = call.arguments.iter().filter_map(Argument::as_expression);
    let callback = arguments.clone().find(|given| inline(given)).or_else(|| match method {
        "transaction" => arguments.filter(|given| named(given)).next_back(),
        _ => arguments.find(|given| named(given)),
    });
    let given = callback.map_or(Callback::ByHand, Callback::Given);
    let found = |object, callback| {
        Some(Opening {
            object,
            method,
            callback,
        })
    };
    match method {
        "$transaction" | "transactional" => found(&member.object, Callback::Given(callback?)),
        "transaction" => found(&member.object, given),
        "startTransaction" if !matches!(member.object.get_inner_expression(), Expression::CallExpression(_)) => {
            found(&member.object, Callback::ByHand)
        }
        "execute" => {
            if let Some(object) = before(&member.object, "transaction") {
                return found(object, Callback::Given(callback?));
            }
            found(before(&member.object, "startTransaction")?, Callback::ByHand)
        }
        _ => None,
    }
}

fn source_client(source: Source) -> Rc<Client> {
    let mut client = (*Client::new(Some(Library::TypeOrm), "typeorm".to_string())).clone();
    client.source = source;
    Rc::new(client)
}

pub fn outer_client<'a>(world: &mut World<'_, 'a>, object: Thing<'a>, method: &str) -> Option<Rc<Client>> {
    let found = match object {
        Thing::Manager(source) | Thing::Runner(source) => source_client(source),
        Thing::Package(source, _) if source.contains("prisma") => return None,
        other => world.client_of(&other)?,
    };
    let library = match method {
        "$transaction" => Some(Library::Prisma),
        "transactional" => Some(Library::Mikro),
        _ => found.library.or_else(|| {
            let sequelize = found.id.to_ascii_lowercase().ends_with("sequelize");
            sequelize.then_some(Library::Sequelize)
        }),
    };
    let mut client = (*found).clone();
    client.library = library;
    Some(Rc::new(client))
}

fn declaring_module(client: &Client) -> Option<usize> {
    client.id.split(':').nth(1)?.split('.').next()?.parse().ok()
}

pub fn ignored(world: &mut World, client: &Client) -> bool {
    let library = client.library;
    let settings = world.settings;
    let looks_up = declaring_module(client).is_some_and(|module| world.looks_up(module));
    looks_up
        || client.follows_transactions
        || (library == Some(Library::Sequelize) && settings.sequelize_cls)
        || (library == Some(Library::TypeOrm) && (client.one_connection || settings.typeorm_single_connection))
        || (library == Some(Library::Drizzle) && client.one_connection)
}

fn migration(text: &str, client: &Client) -> bool {
    let names = [
        "exports.up",
        "exports.down",
        "function up(",
        "function down(",
        "const up",
        "const down",
    ];
    let migrates = names.iter().any(|name| text.contains(name));
    let given = client.id.starts_with("param:") || client.id.starts_with("type:");
    client.library == Some(Library::Knex) && given && migrates
}

fn calls<'a>(current: &Module<'a>) -> Vec<&'a CallExpression<'a>> {
    let mut calls: Vec<&'a CallExpression<'a>> = current
        .semantic
        .nodes()
        .iter()
        .filter_map(|node| match node.kind() {
            AstKind::CallExpression(call) => Some(call),
            _ => None,
        })
        .collect();
    calls.sort_by_key(|call| (call.span.start, std::cmp::Reverse(call.span.end)));
    calls
}

pub fn check<'a>(world: &mut World<'_, 'a>, (module, file): (usize, &str), findings: &mut Findings) {
    let current = world.module(module);
    for call in calls(&current) {
        let Some(transaction) = transaction(world, module, call) else {
            continue;
        };
        if !ignored(world, &transaction.client) && !migration(current.text, &transaction.client) {
            walk::report(world, transaction, (file, &mut *findings));
        }
    }
}

fn transaction<'a>(world: &mut World<'_, 'a>, module: usize, call: &'a CallExpression<'a>) -> Option<Transaction<'a>> {
    let found = opening(call)?;
    world.steps = 0;
    let env = Env::new();
    let object = world.eval(At::new(module, &env), found.object);
    let client = outer_client(world, object, found.method)?;
    let site = Site {
        module,
        call,
        found: &found,
    };
    match found.callback {
        Callback::Given(given) => {
            callback(world, (module, given), client.clone()).or_else(|| unmanaged(world, &site, (given, client)))
        }
        Callback::ByHand => by_hand(world, &site, client),
    }
}

fn unmanaged<'a>(
    world: &mut World<'_, 'a>,
    site: &Site<'_, 'a>,
    (given, client): (&Expression, Rc<Client>),
) -> Option<Transaction<'a>> {
    if site.found.method != "transaction" || !named(given) {
        return None;
    }
    let opened = by_hand(world, site, client)?;
    committed(world.module(site.module).text, &opened).then_some(opened)
}

fn callback<'a>(
    world: &mut World<'_, 'a>,
    (module, given): (usize, &'a Expression<'a>),
    client: Rc<Client>,
) -> Option<Transaction<'a>> {
    let env = Env::new();
    let Thing::Function(at, function, _) = world.eval(At::new(module, &env), given) else {
        return None;
    };
    let (first, span) = (first_binding(function), function.span());
    let text = world.module(at).text;
    let handle = first.map(|id| id.name.to_string());
    let body = &text.get(span.start as usize..span.end as usize)?;
    let client = with_library(client, body, handle.as_deref())?;
    let handles = first.and_then(|id| id.symbol_id.get()).into_iter().collect();
    Some(Transaction {
        client,
        handle,
        handles,
        module: at,
        function,
        start: None,
    })
}
