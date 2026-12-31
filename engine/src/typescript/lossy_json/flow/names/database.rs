//! Database clients, which take a date as the text it is: Prisma, Mongoose, TypeORM and Supabase.
use super::root;
use crate::typescript::lossy_json::project::{File, Top, declared};
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::{GetSpan, Span};

const CLIENTS: [&str; 2] = ["PrismaClient", "Repository"];
const SUPABASE: [&str; 3] = ["createClient", "createServerClient", "createBrowserClient"];
const MAX_DEPTH: usize = 3;

fn creates(file: &File, call: &CallExpression, depth: usize) -> bool {
    let Some(called) = root(&call.callee) else {
        return false;
    };
    let source = file.module.import(called).map(|(source, _)| source);
    if called == "mongoose" || called == "model" && source == Some("mongoose") {
        return true;
    }
    if SUPABASE.contains(&called) && source.is_some_and(|source| source.starts_with("@supabase/")) {
        return true;
    }
    let project = depth < MAX_DEPTH && matches!(call.callee, Expression::Identifier(_));
    project
        && declared(file, called, &mut |file, found| {
            let span = match found {
                Top::Function(function) => Some(function.span),
                other => other.value().map(GetSpan::span),
            };
            span.is_some_and(|span| makes(file, span, depth + 1))
        })
        .unwrap_or(false)
}

/// Something in `span` makes a database client.
fn makes(file: &File, span: Span, depth: usize) -> bool {
    file.nodes.within(span).any(|(_, kind)| match kind {
        AstKind::NewExpression(made) => root(&made.callee).is_some_and(|class| CLIENTS.contains(&class)),
        AstKind::CallExpression(call) => creates(file, call, depth),
        _ => false,
    })
}

/// A type that is a repository, the client itself, or a class of the project that extends it.
fn is_client_type(file: &File, written: &str) -> bool {
    let name = written.split(['<', ' ']).next().unwrap_or_default();
    CLIENTS.contains(&name)
        || declared(file, name, &mut |file, found| {
            let Top::Class(class) = found else {
                return false;
            };
            let heritage = class.heritage.as_ref();
            heritage.is_some_and(|heritage| CLIENTS.contains(&file.nodes.text(heritage.expression.span())))
        })
        .unwrap_or(false)
}

/// The field or parameter `name`, as `private prisma: PrismaService` declares it.
fn is_typed_client(file: &File, name: &str) -> bool {
    file.nodes.within(file.module.program.span).any(|(_, kind)| {
        let written = match kind {
            AstKind::FormalParameter(parameter) => parameter
                .pattern
                .get_binding_identifier()
                .filter(|id| id.name == name)
                .and(parameter.type_annotation.as_ref()),
            AstKind::PropertyDefinition(field) => field
                .key
                .is_specific_static_name(name)
                .then_some(field.type_annotation.as_ref())
                .flatten(),
            _ => None,
        };
        written.is_some_and(|written| is_client_type(file, file.nodes.text(written.type_annotation.span())))
    })
}

/// `const supabase = await createClient()` inside a function.
fn is_local(file: &File, name: &str) -> bool {
    file.nodes.within(file.module.program.span).any(|(_, kind)| match kind {
        AstKind::VariableDeclarator(declarator) => {
            let named = declarator.id.get_binding_identifier().is_some_and(|id| id.name == name);
            named && declarator.init.as_ref().is_some_and(|init| makes(file, init.span(), 0))
        }
        _ => false,
    })
}

/// `tx` in `prisma.$transaction(async (tx) => ...)`.
fn is_transaction(file: &File, name: &str) -> bool {
    let scoping = file.nodes.semantic.scoping();
    let nodes = file.nodes.semantic.nodes();
    scoping
        .symbol_ids()
        .filter(|symbol| scoping.symbol_name(*symbol) == name)
        .any(|symbol| {
            let declaration = scoping.symbol_declaration(symbol);
            matches!(nodes.kind(declaration), AstKind::FormalParameter(_))
                && nodes
                    .ancestor_kinds(declaration)
                    .find_map(|kind| match kind {
                        AstKind::CallExpression(call) => Some(file.nodes.text(call.callee.span())),
                        _ => None,
                    })
                    .is_some_and(|callee| callee.ends_with("$transaction"))
        })
}

pub fn is_database(file: &File, name: &str) -> bool {
    let made = declared(file, name, &mut |file, found| {
        let typed = found
            .written()
            .is_some_and(|written| is_client_type(file, file.nodes.text(written.span())));
        typed || found.value().is_some_and(|value| makes(file, value.span(), 0))
    });
    made.unwrap_or_else(|| is_local(file, name) || is_typed_client(file, name) || is_transaction(file, name))
}

/// The object a method is called on is a database client or something of one.
pub fn is_target(file: &File, owner: &Expression) -> bool {
    let mut inner = owner.get_inner_expression();
    loop {
        match inner {
            Expression::StaticMemberExpression(member) if matches!(member.object, Expression::ThisExpression(_)) => {
                return is_typed_client(file, &member.property.name);
            }
            Expression::StaticMemberExpression(member) => inner = member.object.get_inner_expression(),
            Expression::CallExpression(call) => inner = call.callee.get_inner_expression(),
            _ => break,
        }
    }
    root(owner).is_some_and(|name| is_database(file, name))
}
