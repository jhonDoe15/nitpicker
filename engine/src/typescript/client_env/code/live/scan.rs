//! The reads and names in a piece of code.
use super::super::guards::is_server_only;
use super::super::module::{Module, literal};
use super::super::reads::{member_read, pattern_reads, template_read, whole_read};
use super::{Live, Want};
use oxc_ast::AstKind;
use oxc_ast::ast::ArrowFunctionBody;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

impl<'m, 'b> Live<'m, 'b> {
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
            );
            if !read || !self.whole && is_default(module, id, region) {
                continue;
            }
            match kind {
                AstKind::StaticMemberExpression(_) | AstKind::ComputedMemberExpression(_) => {
                    let private = member_read(module, self.app, id).filter(|_| {
                        !(evaluated && self.is_listed(id, region) || !self.whole && is_returned_entry(module, id))
                    });
                    let read = private
                        .or_else(|| template_read(module, self.app, id))
                        .or_else(|| whole_read(module, self.app, id));
                    if let Some(read) = read.filter(|_| !is_server_only(module, id)) {
                        self.report(read);
                    }
                }
                AstKind::VariableDeclarator(_) => {
                    let reads = pattern_reads(module, self.app, id);
                    if !reads.is_empty() && !is_server_only(module, id) {
                        reads.into_iter().for_each(|read| self.report(read));
                    }
                }
                AstKind::CallExpression(call) => self.call(id, call),
                AstKind::IdentifierReference(identifier) => {
                    let Some(symbol) = module.symbol(identifier).filter(|symbol| module.is_top_level(*symbol)) else {
                        continue;
                    };
                    let imported = module.semantic.scoping().symbol_flags(symbol).is_import();
                    let listed = evaluated && self.is_listed(id, region);
                    if (imported || !self.whole) && !listed && !is_type_use(module, id) && !is_server_only(module, id) {
                        self.symbol(symbol, &Want { members: members_read(module, id), ..Want::default() });
                    }
                }
                _ => {}
            }
        }
    }

    fn is_listed(&self, id: NodeId, region: Span) -> bool {
        let above = self.module.semantic.nodes().ancestors(id).map(|above| above.kind());
        above
            .take_while(|kind| kind.span().start >= region.start && kind.span().end <= region.end)
            .any(|kind| matches!(kind, AstKind::ObjectExpression(_)))
    }
}

/// An entry of the settings object that a function returns: the caller may ask for the other entries only.
fn is_returned_entry(module: &Module, id: NodeId) -> bool {
    let mut listed = false;
    for above in module.semantic.nodes().ancestors(id).map(|above| above.kind()) {
        match above {
            AstKind::ObjectExpression(_) => listed = true,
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
    let above = module.semantic.nodes().ancestors(id).map(|above| above.kind());
    above.take_while(|kind| kind.span().start >= region.start).any(|kind| matches!(kind, AstKind::FormalParameter(_)))
}

fn is_type_use(module: &Module, id: NodeId) -> bool {
    matches!(module.above(id).1, AstKind::TSTypeQuery(_) | AstKind::TSQualifiedName(_) | AstKind::TSTypeReference(_))
}

/// `apiUrl` of `env.apiUrl.trim()` and what follows it.
fn members_read(module: &Module, id: NodeId) -> Vec<String> {
    let mut members = Vec::new();
    let mut inner = id;
    loop {
        let start = module.semantic.nodes().kind(inner).span().start;
        let (above, kind) = module.above(inner);
        let name = match kind {
            AstKind::StaticMemberExpression(member) => Some(member.property.name.to_string()),
            AstKind::ComputedMemberExpression(member) if member.expression.span().start != start => {
                literal(&member.expression)
            }
            _ => None,
        };
        let Some(name) = name else { return members };
        members.push(name);
        inner = above;
    }
}
