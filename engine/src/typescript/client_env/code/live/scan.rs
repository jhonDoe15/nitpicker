//! The reads and names in a piece of code.
use super::super::effects::is_optional;
use super::super::guards::fallbacks::has_browser_choice;
use super::super::guards::is_server_only;
use super::super::module::Module;
use super::super::reads::{clients, dynamic, member_read, pattern_reads, template_read, usage};
use super::{Live, Want};
use crate::typescript::client_env::apps::config::literal;
use oxc_ast::AstKind;
use oxc_ast::ast::{ArrowFunctionBody, CallExpression, Expression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

impl Live<'_, '_> {
    /// Reads the code of a region. `evaluated` marks the value of a constant, which may list settings that the browser
    /// never asks for.
    pub(super) fn scan(&mut self, region: Span, evaluated: bool) {
        let module = self.module;
        for (id, kind) in module.within(region) {
            let read = matches!(
                kind,
                AstKind::StaticMemberExpression(_)
                    | AstKind::ComputedMemberExpression(_)
                    | AstKind::VariableDeclarator(_)
                    | AstKind::CallExpression(_)
                    | AstKind::IdentifierReference(_)
                    | AstKind::ImportExpression(_)
            );
            if !read || !self.whole && is_default(module, id, region) || is_server_only(module, id) {
                continue;
            }
            if self.is_effect && !matches!(kind, AstKind::CallExpression(_)) && is_optional(module, id) {
                continue;
            }
            match kind {
                AstKind::StaticMemberExpression(_) | AstKind::ComputedMemberExpression(_) => {
                    if let AstKind::StaticMemberExpression(member) = kind
                        && module.env_member(&member.object, &member.property.name).is_some()
                        && is_environment(module, id)
                    {
                        self.handed(id);
                    }
                    let kept = clients::is_address(module, id)
                        || !(evaluated && self.is_listed(id, region) || !self.whole && is_returned(module, id, region));
                    let read = member_read(module, self.app, id).filter(|_| kept);
                    if let Some(read) = read.or_else(|| template_read(module, self.app, id)) {
                        self.report(read);
                    }
                }
                AstKind::VariableDeclarator(_) => {
                    for read in pattern_reads(module, self.app, id) {
                        self.report(read);
                    }
                }
                AstKind::CallExpression(call) => {
                    self.call(id, call);
                    self.local_defaults(call);
                }
                AstKind::ImportExpression(import) => {
                    if let Some(source) = literal(&import.source) {
                        for name in dynamic::wanted(module, id) {
                            self.next.push((
                                source.clone(),
                                Want {
                                    name: Some(name),
                                    ..Want::default()
                                },
                            ));
                        }
                    }
                }
                AstKind::IdentifierReference(identifier) => {
                    let Some(symbol) = module.symbol(identifier) else {
                        continue;
                    };
                    if is_environment(module, id) && module.holds_env(symbol) {
                        self.handed(id);
                    }
                    if !module.is_top_level(symbol) || is_type_use(module, id) {
                        continue;
                    }
                    if !module.is_import(symbol) && self.whole {
                        continue;
                    }
                    let listed = evaluated && self.is_listed(id, region);
                    let taken = usage::of(module, id);
                    let reader = (!has_browser_choice(module, id))
                        .then(|| (module.parsed.path.to_string(), module.parsed.place(module.span(id))));
                    for members in taken.paths.into_iter().filter(|_| !listed) {
                        let members = if members.is_empty() && builds_itself(module, id, symbol) {
                            vec!["constructor".to_string()]
                        } else {
                            members
                        };
                        let reader = reader.clone().filter(|_| !members.is_empty());
                        let want = Want {
                            members,
                            arguments: taken.arguments,
                            reader,
                            ..Want::default()
                        };
                        self.symbol(symbol, &want);
                    }
                }
                _ => {}
            }
        }
    }

    fn local_defaults(&mut self, call: &CallExpression) {
        let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
            return;
        };
        let Some(symbol) = self.module.symbol(callee) else {
            return;
        };
        if let AstKind::Function(function) = self.module.declaration(symbol) {
            self.defaults(&function.params, call.arguments.len());
        }
    }

    fn is_listed(&self, id: NodeId, region: Span) -> bool {
        let above = self
            .module
            .semantic
            .nodes()
            .ancestors(id)
            .map(oxc_semantic::AstNode::kind);
        above
            .take_while(|kind| kind.span().start >= region.start && kind.span().end <= region.end)
            .any(|kind| matches!(kind, AstKind::ObjectExpression(_)))
    }
}

/// `new Cart()` inside `Cart`: which methods of the new object run is up to the code that gets it.
fn builds_itself(module: &Module, id: NodeId, symbol: SymbolId) -> bool {
    let is_built = matches!(module.above(id).1, AstKind::NewExpression(new) if new.callee.span() == module.span(id));
    is_built
        && matches!(module.declaration(symbol), AstKind::Class(class) if class.span.contains_inclusive(module.span(id)))
}

/// The node is handed on as a value: nothing is read from it here.
fn is_environment(module: &Module, id: NodeId) -> bool {
    let start = module.span(id).start;
    match module.above(id).1 {
        AstKind::CallExpression(call) => call.arguments.iter().any(|each| each.span().start == start),
        AstKind::ObjectProperty(property) => property.value.span().start == start,
        AstKind::SpreadElement(_) => true,
        _ => false,
    }
}

/// An entry of the settings object that a function returns: the caller may ask for the other entries only.
fn is_returned(module: &Module, id: NodeId, region: Span) -> bool {
    let mut listed = false;
    let above = module.semantic.nodes().ancestors(id).map(oxc_semantic::AstNode::kind);
    for above in above.take_while(|kind| kind.span().start >= region.start && kind.span().end <= region.end) {
        match above {
            AstKind::ObjectExpression(_) => listed = true,
            AstKind::AwaitExpression(_) | AstKind::JSXExpressionContainer(_) => return false,
            AstKind::ReturnStatement(_) => return listed,
            AstKind::ArrowFunctionExpression(arrow) => {
                return listed && !matches!(arrow.body, ArrowFunctionBody::FunctionBody(_));
            }
            AstKind::Function(_) => return false,
            _ => {}
        }
    }
    false
}

/// The value a parameter has when the caller gives none. The caller of a shared function can hand in the browser's own.
fn is_default(module: &Module, id: NodeId, region: Span) -> bool {
    let above = module.semantic.nodes().ancestors(id).map(oxc_semantic::AstNode::kind);
    above
        .take_while(|kind| kind.span().start >= region.start)
        .any(|kind| matches!(kind, AstKind::FormalParameter(_)))
}

fn is_type_use(module: &Module, id: NodeId) -> bool {
    matches!(
        module.above(id).1,
        AstKind::TSTypeQuery(_) | AstKind::TSQualifiedName(_) | AstKind::TSTypeReference(_)
    )
}
