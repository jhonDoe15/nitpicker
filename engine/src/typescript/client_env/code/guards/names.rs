//! Names that say where code runs, such as `isServer` and `process.browser`.
use super::super::module::Module;
use super::Side;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, IdentifierReference, StaticMemberExpression, TSType};
use oxc_semantic::SymbolId;
use oxc_syntax::operator::UnaryOperator;

/// Words that are as often the name of a thing: a request client, a node of the page, an MSW server.
const THINGS: [&str; 5] = ["browser", "client", "dom", "node", "server"];

pub fn named_side(name: &str) -> Option<Side> {
    let plain = name.to_ascii_lowercase().replace('_', "");
    match plain
        .trim_start_matches("is")
        .trim_start_matches("on")
        .trim_start_matches("in")
        .trim_start_matches("running")
    {
        "server" | "serverside" | "ssr" | "node" => Some(Side::Server),
        "browser" | "client" | "clientside" | "canusedom" | "hasdom" | "dom" | "hydrated" => Some(Side::Browser),
        _ => None,
    }
}

fn is_thing(name: &str) -> bool {
    THINGS.contains(&name.to_ascii_lowercase().as_str())
}

/// The name holds true or false: its type says so, or it is imported and only ever tested.
fn is_flag(module: &Module, symbol: SymbolId) -> bool {
    let is_boolean = |pattern: Option<&TSType>| matches!(pattern, Some(TSType::TSBooleanKeyword(_)));
    if module.semantic.scoping().symbol_is_mutated(symbol) {
        return false;
    }
    match module.declaration(symbol) {
        AstKind::VariableDeclarator(declarator) => {
            let init = declarator.init.as_ref().map(Expression::get_inner_expression);
            is_boolean(declarator.type_annotation.as_ref().map(|note| &note.type_annotation))
                || matches!(
                    init,
                    Some(Expression::BooleanLiteral(_) | Expression::BinaryExpression(_))
                )
                || matches!(init, Some(Expression::UnaryExpression(unary))
                    if unary.operator == UnaryOperator::LogicalNot)
        }
        AstKind::FormalParameter(parameter) => {
            matches!(parameter.pattern, BindingPattern::BindingIdentifier(_))
                && is_boolean(parameter.type_annotation.as_ref().map(|note| &note.type_annotation))
        }
        _ => module.is_import(symbol) && module.uses(symbol).all(|id| is_tested(module, id)),
    }
}

fn is_tested(module: &Module, id: oxc_semantic::NodeId) -> bool {
    match module.above(id).1 {
        AstKind::IfStatement(_) | AstKind::LogicalExpression(_) | AstKind::ConditionalExpression(_) => true,
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::LogicalNot,
        _ => false,
    }
}

/// A name used as a test.
pub fn of_value(module: &Module, identifier: &IdentifierReference) -> Option<Side> {
    let name = identifier.name.as_str();
    let is_said = !is_thing(name) || module.symbol(identifier).is_some_and(|symbol| is_flag(module, symbol));
    named_side(name).filter(|_| is_said)
}

/// `process.browser`, `process.versions.node` or `config.isServer`.
pub fn member_side(member: &StaticMemberExpression) -> Option<Side> {
    let name = member.property.name.as_str();
    let owner = match member.object.get_inner_expression() {
        Expression::Identifier(object) => object.name.as_str(),
        Expression::StaticMemberExpression(object) => object.property.name.as_str(),
        Expression::ChainExpression(_) => "versions",
        _ => "",
    };
    match name {
        "NEXT_RUNTIME" => Some(Side::Server),
        _ if is_thing(name) && !matches!(owner, "process" | "versions") => None,
        _ => named_side(name),
    }
}
