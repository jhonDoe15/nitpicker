use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_semantic::NodeId;
use oxc_span::Span;

const STORES: [&str; 14] = [
    "db", "database", "prisma", "tx", "trx", "repo", "repository", "model", "collection", "knex", "sequelize",
    "manager", "dao", "store",
];
const OWN: [&str; 6] = ["save", "findById", "findByPk", "findByIdAndUpdate", "findOneByOrFail", "findOneBy"];

fn names_a_store(name: &str) -> bool {
    words(name).iter().any(|word| {
        STORES.iter().any(|store| word == store || word.strip_suffix('s') == Some(store)) || word == "repositories"
    })
}

pub fn is_store(receiver: &Expression) -> bool {
    match receiver.get_inner_expression() {
        Expression::Identifier(name) => {
            names_a_store(&name.name) || name.name.starts_with(|first: char| first.is_ascii_uppercase())
        }
        Expression::StaticMemberExpression(member) => {
            names_a_store(&member.property.name) || is_store(&member.object)
        }
        Expression::CallExpression(call) => is_store(&call.callee),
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
        OWN.contains(&name) || is_store(&member.object) && !matches!(name, "parse" | "stringify" | "keys")
    });
    stores.filter_map(|node| outermost(nodes, node.id())).collect()
}
