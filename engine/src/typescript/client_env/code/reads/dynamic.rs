//! Which exports of a module loaded with `import()` the code goes on to use.
use super::super::module::Module;
use super::key_text;
use super::usage::names_read;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, BindingPattern, Expression};
use oxc_semantic::NodeId;

fn bound(module: &Module, pattern: &BindingPattern) -> Vec<String> {
    match pattern {
        BindingPattern::ObjectPattern(taken) => {
            taken.properties.iter().filter_map(|each| key_text(&each.key)).collect()
        }
        other => {
            let symbol = other.get_binding_identifier().and_then(|id| id.symbol_id.get());
            symbol.map(|symbol| names_read(module, symbol)).unwrap_or_default()
        }
    }
}

/// `.then((module) => module.Map)`.
fn taken_by_then(module: &Module, call: NodeId) -> Vec<String> {
    let AstKind::CallExpression(then) = module.semantic.nodes().kind(call) else {
        return Vec::new();
    };
    match then
        .arguments
        .first()
        .and_then(Argument::as_expression)
        .map(Expression::get_inner_expression)
    {
        Some(Expression::ArrowFunctionExpression(arrow)) => arrow
            .params
            .items
            .first()
            .map(|first| bound(module, &first.pattern))
            .unwrap_or_default(),
        Some(Expression::FunctionExpression(function)) => function
            .params
            .items
            .first()
            .map(|first| bound(module, &first.pattern))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The names wanted from the module; `lazy` and `dynamic` take its default export.
pub fn wanted(module: &Module, id: NodeId) -> Vec<String> {
    let (mut above, mut kind) = module.above(id);
    while matches!(kind, AstKind::AwaitExpression(_)) {
        (above, kind) = module.above(above);
    }
    let names = match kind {
        AstKind::VariableDeclarator(declarator) => bound(module, &declarator.id),
        AstKind::StaticMemberExpression(member) if member.property.name == "then" => {
            taken_by_then(module, module.above(above).0)
        }
        AstKind::StaticMemberExpression(member) => vec![member.property.name.to_string()],
        _ => Vec::new(),
    };
    if names.is_empty() {
        vec!["default".to_string()]
    } else {
        names
    }
}
