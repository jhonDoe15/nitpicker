use super::{Flow, Walk, Way};
use crate::typescript::unrounded_cents::known::client::{self, amount_field};
use crate::typescript::unrounded_cents::known::schema::key_name;
use crate::typescript::unrounded_cents::value::names;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, JSXAttributeName, JSXElementName};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

const DEPTH: usize = 40;

impl<'b> Flow<'_, 'b> {
    pub fn property(&self, walk: &mut Walk, id: NodeId, name: &str, object: Option<SymbolId>) {
        let parent = self.parent_field(id);
        if parent.as_deref() == Some("metadata") {
            return;
        }
        let mut services = Vec::new();
        match object {
            Some(symbol) => self.used_by(symbol, &mut services, 0),
            None => self.calls_around(id, &mut services, 0),
        }
        let sent = services
            .into_iter()
            .find(|service| amount_field(service, name, parent.as_deref()));
        if let Some(service) = sent {
            walk.add(Way::Sent(service), self.nodes.semantic.nodes().kind(id).span());
        } else if names::says_cents(name) {
            walk.add(Way::Kept, self.nodes.semantic.nodes().kind(id).span());
            if let Some(sink) = walk.sinks.last_mut() {
                sink.cents = true;
            }
        }
    }

    fn parent_field(&self, id: NodeId) -> Option<String> {
        let (object, kind) = self.nodes.above(id);
        if !matches!(kind, AstKind::ObjectExpression(_)) {
            return None;
        }
        match self.nodes.above(object).1 {
            AstKind::ObjectProperty(property) => key_name(&property.key),
            _ => None,
        }
    }

    fn calls_around(&self, id: NodeId, services: &mut Vec<&'static str>, depth: usize) {
        let mut at = id;
        for _ in 0..DEPTH {
            let here = self.nodes.semantic.nodes().kind(at).span();
            let (above_id, above) = self.nodes.above(at);
            match above {
                AstKind::CallExpression(call) if call.callee.span() != here => {
                    services.extend(client::of_call(self.nodes, self.known, &call.callee, &call.arguments));
                }
                AstKind::NewExpression(made) if made.callee.span() != here => {
                    services.extend(client::of_call(self.nodes, self.known, &made.callee, &made.arguments));
                }
                AstKind::VariableDeclarator(declarator) => {
                    let name = declarator.id.get_binding_identifier();
                    if let Some(symbol) = name.and_then(|name| name.symbol_id.get()) {
                        self.used_by(symbol, services, depth + 1);
                    }
                    return;
                }
                AstKind::Program(_) | AstKind::Function(_) | AstKind::ExpressionStatement(_) => return,
                _ => {}
            }
            if !services.is_empty() {
                return;
            }
            at = above_id;
        }
    }

    fn used_by(&self, symbol: SymbolId, services: &mut Vec<&'static str>, depth: usize) {
        if depth > 2 {
            return;
        }
        for used in self.nodes.uses(symbol).collect::<Vec<_>>() {
            let (_, above) = self.nodes.above(used);
            if !matches!(above, AstKind::StaticMemberExpression(_)) {
                self.calls_around(used, services, depth);
            }
        }
    }

    pub fn attribute(&self, walk: &mut Walk, container: NodeId, here: Span) {
        let (attribute, AstKind::JSXAttribute(found)) = self.nodes.above(container) else {
            return;
        };
        let JSXAttributeName::Identifier(name) = &found.name else {
            return;
        };
        let (_, AstKind::JSXOpeningElement(element)) = self.nodes.above(attribute) else {
            return;
        };
        let JSXElementName::IdentifierReference(tag) = &element.name else {
            return;
        };
        if let Some(service) = self.known.component(tag.name.as_str())
            && amount_field(service, name.name.as_str(), None)
        {
            walk.add(Way::Sent(service), here);
        }
    }

    pub fn is_paid(&self, other: &Expression) -> bool {
        match other.without_parentheses() {
            Expression::Identifier(name) => names::is_paid(name.name.as_str()),
            Expression::StaticMemberExpression(member) => names::is_paid(member.property.name.as_str()),
            _ => false,
        }
    }
}
