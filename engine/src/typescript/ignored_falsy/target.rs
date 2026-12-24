use super::field::shapes::Shape;
use super::field::{Lazy, Use};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const STORED: [&str; 7] =
    ["findById", "findByPk", "findOne", "findOneBy", "findOneByOrFail", "findUnique", "findUniqueOrThrow"];
const SEARCHES: [&str; 6] = ["find", "findMany", "findAll", "count", "findAndCount", "findFirst"];
const CHANGES: [&str; 9] = [
    "update", "updateOne", "updateMany", "findByIdAndUpdate", "findOneAndUpdate", "upsert", "set", "save", "patch",
];
const CREATES: [&str; 4] = ["create", "insert", "insertOne", "insertMany"];

pub mod store;

pub struct Target<'f> {
    pub usage: Use,
    pub new: bool,
    pub shape: Option<&'f Shape>,
}

fn method<'b>(called: &'b Expression<'b>) -> Option<(&'b str, &'b Expression<'b>)> {
    match called.without_parentheses() {
        Expression::StaticMemberExpression(member) => Some((member.property.name.as_str(), &member.object)),
        _ => None,
    }
}

fn kind_of(name: &str) -> Option<(Use, bool)> {
    if CHANGES.contains(&name) {
        Some((Use::Change, false))
    } else if SEARCHES.contains(&name) {
        Some((Use::Search, false))
    } else if CREATES.contains(&name) {
        Some((Use::Change, true))
    } else {
        None
    }
}

fn model_of<'f>(fields: &'f Lazy<'_>, expression: &Expression) -> Option<&'f Shape> {
    match expression.without_parentheses() {
        Expression::Identifier(name) => fields.model(&name.name),
        _ => None,
    }
}

pub fn of_object<'f>(nodes: &Nodes, fields: &'f Lazy<'_>, id: NodeId, depth: usize) -> Option<Target<'f>> {
    let mut at = id;
    for _ in 0..12 {
        let here = nodes.semantic.nodes().kind(at).span();
        let (above_id, above) = nodes.above(at);
        match above {
            AstKind::CallExpression(call) if call.callee.span() != here => {
                if let Some((name, object)) = method(&call.callee)
                    && let Some((usage, new)) = kind_of(name)
                    && store::is_store(object)
                {
                    return Some(Target { usage, new, shape: model_of(fields, object) });
                }
            }
            AstKind::NewExpression(made) => {
                return Some(Target { usage: Use::Change, new: true, shape: model_of(fields, &made.callee) });
            }
            AstKind::VariableDeclarator(declarator) => {
                let symbol = declarator.id.get_binding_identifier().and_then(|name| name.symbol_id.get())?;
                return of_symbol(nodes, fields, symbol, depth + 1);
            }
            AstKind::Function(_) | AstKind::Program(_) | AstKind::ExpressionStatement(_) => return None,
            _ => {}
        }
        at = above_id;
    }
    None
}

pub fn of_symbol<'f>(nodes: &Nodes, fields: &'f Lazy<'_>, symbol: SymbolId, depth: usize) -> Option<Target<'f>> {
    if depth > 2 {
        return None;
    }
    nodes.uses(symbol).collect::<Vec<_>>().into_iter().find_map(|used| {
        let (_, above) = nodes.above(used);
        match above {
            AstKind::StaticMemberExpression(_) => None,
            _ => of_object(nodes, fields, used, depth),
        }
    })
}

pub fn of_record<'f>(nodes: &Nodes, fields: &'f Lazy<'_>, record: &IdentifierReference) -> Option<Target<'f>> {
    let symbol = nodes.symbol(record)?;
    let declarator = nodes.declarator(symbol)?;
    let mut init = declarator.init.as_ref()?.get_inner_expression();
    if let Expression::AwaitExpression(found) = init {
        init = found.argument.get_inner_expression();
    }
    match init {
        Expression::CallExpression(call) => {
            let (name, object) = method(&call.callee)?;
            let stored = STORED.contains(&name);
            stored.then(|| Target { usage: Use::Change, new: false, shape: model_of(fields, object) })
        }
        Expression::NewExpression(made) => {
            Some(Target { usage: Use::Change, new: true, shape: model_of(fields, &made.callee) })
        }
        Expression::ObjectExpression(_) => of_symbol(nodes, fields, symbol, 0),
        _ => None,
    }
}
