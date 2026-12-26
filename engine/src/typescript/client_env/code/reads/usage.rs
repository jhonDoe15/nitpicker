//! How code uses a name: which members it takes out of it, and how it calls it.
use super::super::module::Module;
use super::key_text;
use crate::typescript::client_env::apps::config::literal;
use oxc_ast::AstKind;
use oxc_ast::ast::BindingPattern;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const MAX_HOLDERS: usize = 3;

#[derive(Default)]
pub struct Usage {
    pub paths: Vec<Vec<String>>,
    /// How many arguments the name is called with, when it is called right away.
    pub arguments: Option<usize>,
}

/// `apiUrl` of `env.apiUrl.trim()`, of `getConfig().apiUrl` and of `const { apiUrl } = config`.
pub fn of(module: &Module, id: NodeId) -> Usage {
    of_held(module, id, 0)
}

/// What is taken from a name that only holds it: `const api = new Api(); api.load()`.
fn through_name(module: &Module, symbol: SymbolId, members: &[String], depth: usize) -> Vec<Vec<String>> {
    let uses = module.uses(symbol).flat_map(|id| of_held(module, id, depth + 1).paths);
    uses.map(|path| [members.to_vec(), path].concat()).collect()
}

fn of_held(module: &Module, id: NodeId, depth: usize) -> Usage {
    let mut members = Vec::new();
    let mut usage = Usage::default();
    let mut inner = id;
    loop {
        let start = module.span(inner).start;
        let (above, kind) = module.above(inner);
        match kind {
            AstKind::StaticMemberExpression(member) if member.object.span().start == start => {
                members.push(member.property.name.to_string());
            }
            AstKind::ComputedMemberExpression(member) if member.expression.span().start != start => {
                let Some(name) = literal(&member.expression) else {
                    break;
                };
                members.push(name);
            }
            AstKind::CallExpression(call) if call.callee.span().start == start => {
                if members.is_empty() && usage.arguments.is_none() {
                    usage.arguments = Some(call.arguments.len());
                }
            }
            AstKind::NewExpression(new) if new.callee.span().start == start => {}
            AstKind::AwaitExpression(_) => {}
            AstKind::VariableDeclarator(declarator) => {
                let holder = declarator.id.get_binding_identifier().and_then(|id| id.symbol_id.get());
                if let Some(symbol) = holder.filter(|_| depth < MAX_HOLDERS && is_local(module, above)) {
                    let paths = through_name(module, symbol, &members, depth);
                    if !paths.is_empty() {
                        usage.paths = paths;
                        return usage;
                    }
                }
                if let BindingPattern::ObjectPattern(pattern) = &declarator.id {
                    let keys: Vec<String> = pattern
                        .properties
                        .iter()
                        .filter_map(|each| key_text(&each.key))
                        .collect();
                    if !keys.is_empty() && pattern.rest.is_none() {
                        usage.paths = keys
                            .into_iter()
                            .map(|key| [members.clone(), vec![key]].concat())
                            .collect();
                        return usage;
                    }
                }
                break;
            }
            _ => break,
        }
        inner = above;
    }
    usage.paths = vec![members];
    usage
}

/// No other module can reach the name that the declarator binds.
fn is_local(module: &Module, declarator: NodeId) -> bool {
    let declaration = module.above(declarator).0;
    !matches!(module.above(declaration).1, AstKind::ExportDeclaration(_))
}

/// The names that code reads from an object held under a name.
pub fn names_read(module: &Module, symbol: SymbolId) -> Vec<String> {
    let uses = module.uses(symbol).map(|id| of(module, id));
    uses.flat_map(|usage| usage.paths)
        .filter_map(|path| path.into_iter().next())
        .collect()
}
