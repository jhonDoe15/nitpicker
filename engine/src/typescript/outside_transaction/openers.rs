use super::report::Findings;
use super::things::{Callable, Client, Env, Library, Source, Thing, World};
use super::walk::{self, Transaction};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, AssignmentTarget, CallExpression, Expression, IdentifierReference};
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
        "transaction" => arguments.filter(|given| named(given)).last(),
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
            Callback::Given(given) => callback(world, module, given, client.clone()).or_else(|| {
                let unmanaged = found.method == "transaction" && named(given);
                let opened = unmanaged.then(|| by_hand(world, module, call, &found, client))??;
                committed(world.module(module).text, &opened).then_some(opened)
            }),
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

fn committed(text: &str, opened: &Transaction) -> bool {
    let handle = opened.handle.as_deref().unwrap_or_default();
    [".commit(", ".rollback("]
        .iter()
        .any(|end| text.contains(&format!("{handle}{end}")))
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
    let (first, span) = (function.first_binding(), function.span());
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
    let scoping = current.semantic.scoping();
    let declared = |id: &IdentifierReference| scoping.get_reference(id.reference_id.get()?).symbol_id();
    let bound = nodes.ancestors(node).take(3).find_map(|above| match above.kind() {
        AstKind::VariableDeclarator(declarator) => {
            let id = declarator.id.get_binding_identifier()?;
            Some((id.name.to_string(), id.symbol_id.get()?))
        }
        AstKind::AssignmentExpression(assigned) => match &assigned.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => Some((id.name.to_string(), declared(id)?)),
            _ => None,
        },
        _ => None,
    });
    let (handle, symbol) = match (found.method, bound) {
        ("startTransaction", _) => {
            let Expression::Identifier(runner) = found.object.get_inner_expression() else {
                return None;
            };
            (runner.name.to_string(), declared(runner)?)
        }
        (_, bound) => bound?,
    };
    let span = function.span();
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
