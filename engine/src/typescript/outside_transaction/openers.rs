use super::report::Findings;
use super::things::{Callable, Client, Env, Library, Source, Thing, World};
use super::walk::{self, Transaction};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::GetSpan;
use regex::Regex;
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

fn function_like(expression: &Expression) -> bool {
    matches!(
        expression.get_inner_expression(),
        Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::Identifier(_)
            | Expression::ArrayExpression(_)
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
    let callback = call
        .arguments
        .iter()
        .filter_map(Argument::as_expression)
        .find(|given| function_like(given));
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

fn inferred(body: &str, handle: &str) -> Option<Library> {
    let used = |methods: &str| {
        let pattern = format!(r"\b{}\s*\.\s*(?:{methods})\b", regex::escape(handle));
        Regex::new(&pattern).is_ok_and(|pattern| pattern.is_match(body))
    };
    let called = Regex::new(&format!(r"\b{}\s*\(", regex::escape(handle)));
    if used("insert|update|delete|select|selectDistinct|query|execute") {
        Some(Library::Drizzle)
    } else if used("selectFrom|insertInto|updateTable|deleteFrom") {
        Some(Library::Kysely)
    } else if used("save|getRepository|findOne|findOneBy") {
        Some(Library::TypeOrm)
    } else {
        called
            .is_ok_and(|called| called.is_match(body))
            .then_some(Library::Knex)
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
        _ => found.library,
    };
    let mut client = (*found).clone();
    client.library = library;
    Some(Rc::new(client))
}

fn declaring_module(client: &Client) -> Option<usize> {
    client.id.split(':').nth(1)?.split('.').next()?.parse().ok()
}

pub fn ignored(world: &World, client: &Client) -> bool {
    let library = client.library;
    let settings = world.settings;
    let looks_up =
        declaring_module(client).is_some_and(|module| world.project.modules[module].text.contains("AsyncLocalStorage"));
    looks_up
        || client.follows_transactions
        || (library == Some(Library::Sequelize) && settings.sequelize_cls)
        || (library == Some(Library::TypeOrm) && (client.one_connection || settings.typeorm_single_connection))
        || (library == Some(Library::Drizzle) && client.one_connection)
}

fn migration(text: &str, client: &Client) -> bool {
    let migrates = text.contains("exports.up") || text.contains("function up(");
    client.library == Some(Library::Knex) && client.id.starts_with("param:") && migrates
}

pub fn check<'a>(world: &mut World<'_, 'a>, module: usize, file: &str, findings: &mut Findings) {
    let current = world.module(module);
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
    for call in calls {
        let Some(found) = opening(call) else { continue };
        world.steps = 0;
        let object = world.eval(module, found.object, &Env::new(), 0);
        let Some(client) = outer_client(world, object, found.method) else {
            continue;
        };
        let transaction = match found.callback {
            Callback::Given(given) => callback(world, module, given, client),
            Callback::ByHand => by_hand(world, module, call, &found, client),
        };
        let Some(transaction) = transaction else { continue };
        if !ignored(world, &transaction.client) && !migration(current.text, &transaction.client) {
            walk::report(world, transaction, file, findings);
        }
    }
}

fn with_library(client: Rc<Client>, body: &str, handle: Option<&str>) -> Option<Rc<Client>> {
    if client.library.is_some() {
        return Some(client);
    }
    let mut known = (*client).clone();
    known.library = Some(inferred(body, handle?)?);
    Some(Rc::new(known))
}

fn callback<'a>(
    world: &mut World<'_, 'a>,
    module: usize,
    given: &'a Expression<'a>,
    client: Rc<Client>,
) -> Option<Transaction<'a>> {
    let Thing::Function(at, function, _) = world.eval(module, given, &Env::new(), 0) else {
        return None;
    };
    let (parameters, span) = match function {
        Callable::Function(function) => (&function.params, function.span),
        Callable::Arrow(arrow) => (&arrow.params, arrow.span),
    };
    let first = parameters
        .items
        .first()
        .and_then(|parameter| parameter.pattern.get_binding_identifier());
    let text = world.module(at).text;
    let handle = first.map(|id| id.name.to_string());
    let body = &text[span.start as usize..span.end as usize];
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

fn by_hand<'a>(
    world: &mut World<'_, 'a>,
    module: usize,
    call: &'a CallExpression<'a>,
    found: &Opening<'a>,
    client: Rc<Client>,
) -> Option<Transaction<'a>> {
    let current = world.module(module);
    let nodes = current.semantic.nodes();
    let node = call.node_id.get();
    let function = nodes.ancestors(node).find_map(|above| match above.kind() {
        AstKind::Function(function) => Some(Callable::Function(function)),
        AstKind::ArrowFunctionExpression(arrow) => Some(Callable::Arrow(arrow)),
        _ => None,
    })?;
    let bound = nodes.ancestors(node).take(3).find_map(|above| match above.kind() {
        AstKind::VariableDeclarator(declarator) => declarator.id.get_binding_identifier(),
        _ => None,
    });
    let (handle, symbol) = match (found.method, bound) {
        ("startTransaction", _) => {
            let Expression::Identifier(runner) = found.object.get_inner_expression() else {
                return None;
            };
            let reference = runner.reference_id.get()?;
            let symbol = current.semantic.scoping().get_reference(reference).symbol_id()?;
            (runner.name.to_string(), symbol)
        }
        (_, Some(id)) => (id.name.to_string(), id.symbol_id.get()?),
        _ => return None,
    };
    let span = match function {
        Callable::Function(function) => function.span,
        Callable::Arrow(arrow) => arrow.span,
    };
    let body = &current.text[span.start as usize..span.end as usize];
    Some(Transaction {
        client: with_library(client, body, Some(&handle))?,
        handle: Some(handle),
        handles: vec![symbol],
        module,
        function,
        start: Some(call.span().start),
    })
}
