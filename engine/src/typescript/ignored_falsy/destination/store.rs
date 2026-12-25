use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

const STORES: [&str; 12] =
    ["db", "database", "prisma", "tx", "trx", "repo", "repository", "model", "collection", "knex", "sequelize", "dao"];
const MODEL_SOURCES: [&str; 5] = ["model", "entit", "db", "schema", "database"];
const OWN: [&str; 6] = ["save", "findById", "findByPk", "findByIdAndUpdate", "findOneByOrFail", "findOneBy"];

fn names_a_store(name: &str) -> bool {
    matches!(name, "manager" | "entityManager")
        || words(name).iter().any(|word| {
            STORES.iter().any(|store| word == store || word.strip_suffix('s') == Some(store)) || word == "repositories"
        })
}

fn of_the_project(source: &str) -> bool {
    source.starts_with(['.', '#']) || source.starts_with("@/") || source.starts_with("~/") || {
        let lower = source.to_ascii_lowercase();
        MODEL_SOURCES.iter().any(|sign| lower.contains(sign))
    }
}

fn is_model(nodes: &Nodes, name: &IdentifierReference) -> bool {
    if !name.name.starts_with(|first: char| first.is_ascii_uppercase()) {
        return false;
    }
    let Some(symbol) = nodes.symbol(name) else { return false };
    let declared = nodes.semantic.scoping().symbol_declaration(symbol);
    let around = std::iter::once(declared).chain(nodes.semantic.nodes().ancestor_ids(declared));
    around.map(|id| nodes.semantic.nodes().kind(id)).any(|kind| match kind {
        AstKind::ImportDeclaration(import) => import.source.value.as_str().is_some_and(of_the_project),
        AstKind::VariableDeclarator(declarator) => {
            let text = declarator.init.as_ref().map(|init| nodes.text(init.span())).unwrap_or_default();
            let required = text.split_once("require(").is_some_and(|(_, source)| {
                of_the_project(source.trim_start_matches(['\'', '"']))
            });
            required || ["model(", "define(", "models."].iter().any(|sign| text.contains(sign))
        }
        AstKind::Class(class) => class.heritage.is_some() || !class.decorators.is_empty(),
        _ => false,
    })
}

pub fn is_store(nodes: &Nodes, receiver: &Expression) -> bool {
    match receiver.get_inner_expression() {
        Expression::Identifier(name) => names_a_store(&name.name) || is_model(nodes, name),
        Expression::StaticMemberExpression(member) => {
            names_a_store(&member.property.name) || is_store(nodes, &member.object)
        }
        Expression::CallExpression(call) => is_store(nodes, &call.callee),
        _ => false,
    }
}

fn outermost(nodes: &Nodes, id: NodeId) -> Option<Span> {
    let functions = nodes.semantic.nodes().ancestor_ids(id).filter_map(|above| {
        match nodes.semantic.nodes().kind(above) {
            AstKind::Function(function) => Some(function.span),
            AstKind::ArrowFunctionExpression(arrow) => Some(arrow.span),
            _ => None,
        }
    });
    functions.last()
}

pub fn users(nodes: &Nodes) -> Vec<Span> {
    let stores = nodes.semantic.nodes().iter().filter(|node| {
        let AstKind::CallExpression(call) = node.kind() else { return false };
        let Expression::StaticMemberExpression(member) = &call.callee else { return false };
        let name = member.property.name.as_str();
        OWN.contains(&name) || is_store(nodes, &member.object) && !matches!(name, "parse" | "stringify" | "keys")
    });
    stores.filter_map(|node| outermost(nodes, node.id())).collect()
}
