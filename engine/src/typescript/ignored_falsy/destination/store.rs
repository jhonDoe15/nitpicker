use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

const STORES: [&str; 12] = [
    "db",
    "database",
    "prisma",
    "tx",
    "trx",
    "repo",
    "repository",
    "model",
    "collection",
    "knex",
    "sequelize",
    "dao",
];
const MODEL_SOURCES: [&str; 5] = ["model", "entit", "db", "schema", "database"];
const QUERIES: [&str; 13] = [
    "find",
    "findOne",
    "findMany",
    "findUnique",
    "findAll",
    "findById",
    "findByPk",
    "findByIdAndUpdate",
    "findOneAndUpdate",
    "updateOne",
    "updateMany",
    "insertMany",
    "countDocuments",
];
const OWN: [&str; 6] = [
    "save",
    "findById",
    "findByPk",
    "findByIdAndUpdate",
    "findOneByOrFail",
    "findOneBy",
];

fn names_a_store(name: &str) -> bool {
    matches!(name, "manager" | "entityManager")
        || words(name).iter().any(|word| {
            STORES
                .iter()
                .any(|store| word == store || word.strip_suffix('s') == Some(store))
                || word == "repositories"
        })
}

fn names_a_model(source: &str) -> bool {
    let lower = source.to_ascii_lowercase();
    MODEL_SOURCES.iter().any(|sign| lower.contains(sign))
}

fn is_of_the_project(source: &str) -> bool {
    source.starts_with(['.', '#']) || source.starts_with("@/") || source.starts_with("~/") || names_a_model(source)
}

fn is_queried(nodes: &Nodes, symbol: SymbolId) -> bool {
    nodes.uses(symbol).any(|used| {
        matches!(nodes.above(used), (_, AstKind::StaticMemberExpression(member))
            if QUERIES.contains(&member.property.name.as_str()))
    })
}

fn is_model(nodes: &Nodes, name: &IdentifierReference) -> bool {
    if !name.name.starts_with(|first: char| first.is_ascii_uppercase()) {
        return false;
    }
    let Some(symbol) = nodes.symbol(name) else { return false };
    let declared = nodes.semantic.scoping().symbol_declaration(symbol);
    let around = std::iter::once(declared).chain(nodes.semantic.nodes().ancestor_ids(declared));
    around.map(|id| nodes.semantic.nodes().kind(id)).any(|kind| match kind {
        AstKind::ImportDeclaration(import) => import
            .source
            .value
            .as_str()
            .is_some_and(|source| names_a_model(source) || is_of_the_project(source) && is_queried(nodes, symbol)),
        AstKind::VariableDeclarator(declarator) => {
            let text = declarator
                .init
                .as_ref()
                .map(|init| nodes.text(init.span()))
                .unwrap_or_default();
            let required = text.split_once("require(").is_some_and(|(_, source)| {
                let source = source.trim_start_matches(['\'', '"']);
                let path = source.split(['\'', '"']).next().unwrap_or_default();
                names_a_model(path) || is_of_the_project(path) && is_queried(nodes, symbol)
            });
            required || ["model(", "define(", "models."].iter().any(|sign| text.contains(sign))
        }
        AstKind::Class(class) => {
            let based = class
                .heritage
                .as_ref()
                .is_some_and(|base| nodes.text(base.expression.span()) == "Model");
            based || !class.decorators.is_empty() || is_queried(nodes, symbol)
        }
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
    let functions =
        nodes
            .semantic
            .nodes()
            .ancestor_ids(id)
            .filter_map(|above| match nodes.semantic.nodes().kind(above) {
                AstKind::Function(function) => Some(function.span),
                AstKind::ArrowFunctionExpression(arrow) => Some(arrow.span),
                _ => None,
            });
    functions.last()
}

pub fn users(nodes: &Nodes) -> Vec<Span> {
    let stores = nodes.semantic.nodes().iter().filter(|node| {
        let AstKind::CallExpression(call) = node.kind() else {
            return false;
        };
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return false;
        };
        let name = member.property.name.as_str();
        OWN.contains(&name) || is_store(nodes, &member.object) && !matches!(name, "parse" | "stringify" | "keys")
    });
    stores.filter_map(|node| outermost(nodes, node.id())).collect()
}
