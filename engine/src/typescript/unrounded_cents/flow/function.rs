use super::{Flow, Walk, Way};
use crate::typescript::unrounded_cents::known::client::callee;
use crate::typescript::unrounded_cents::known::schema::key_name;
use crate::typescript::unrounded_cents::value::names;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

const COLLECTING: [&str; 4] = ["map", "flatMap", "reduce", "from"];

impl Flow<'_, '_> {
    pub fn returned(&self, walk: &mut Walk, id: NodeId, here: Span) {
        if let Some(function) = self.nodes.function(id) {
            self.gives(walk, function, here);
        }
    }

    pub fn body(&self, walk: &mut Walk, arrow: NodeId, here: Span) {
        let AstKind::ArrowFunctionExpression(found) = self.nodes.semantic.nodes().kind(arrow) else {
            return;
        };
        if found
            .get_expression()
            .is_some_and(|body| body.span().contains_inclusive(here))
        {
            self.gives(walk, arrow, here);
        }
    }

    pub fn statement(&self, walk: &mut Walk, id: NodeId, here: Span) {
        let (body, kind) = self.nodes.above(id);
        if matches!(kind, AstKind::FunctionBody(_)) {
            let (arrow, kind) = self.nodes.above(body);
            if matches!(kind, AstKind::ArrowFunctionExpression(found) if found.get_expression().is_some()) {
                self.gives(walk, arrow, here);
            }
        }
    }

    fn name_of(&self, function: NodeId) -> (Option<String>, Option<SymbolId>) {
        let (_, above) = self.nodes.above(function);
        match (self.nodes.semantic.nodes().kind(function), above) {
            (_, AstKind::VariableDeclarator(declarator)) => {
                let name = declarator.id.get_binding_identifier();
                (
                    name.map(|name| name.name.to_string()),
                    name.and_then(|name| name.symbol_id.get()),
                )
            }
            (_, AstKind::MethodDefinition(method)) => (key_name(&method.key), None),
            (_, AstKind::PropertyDefinition(property)) => (key_name(&property.key), None),
            (_, AstKind::ObjectProperty(property)) => (key_name(&property.key), None),
            (AstKind::Function(found), _) => {
                let id = found.id.as_ref();
                (id.map(|id| id.name.to_string()), id.and_then(|id| id.symbol_id.get()))
            }
            _ => (None, None),
        }
    }

    pub fn goes_to_cents(&self, id: NodeId) -> bool {
        for above in self.nodes.semantic.nodes().ancestor_ids(id) {
            let named = match self.nodes.semantic.nodes().kind(above) {
                AstKind::ObjectProperty(property) => key_name(&property.key),
                AstKind::VariableDeclarator(declarator) => {
                    declarator.id.get_binding_identifier().map(|name| name.name.to_string())
                }
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => {
                    return self.name_of(above).0.is_some_and(|name| names::says_cents(&name));
                }
                _ => None,
            };
            if named.is_some_and(|name| names::says_cents(&name)) {
                return true;
            }
        }
        false
    }

    fn gives(&self, walk: &mut Walk, function: NodeId, here: Span) {
        let (call, above) = self.nodes.above(function);
        if let AstKind::CallExpression(found) = above {
            if callee(&found.callee).is_some_and(|(_, name)| COLLECTING.contains(&name)) {
                self.up(walk, call);
            }
            return;
        }
        if let Some(entered) = walk.entered.remove(&function) {
            self.up(walk, entered);
            return;
        }
        if !walk.given.insert(function) {
            return;
        }
        let (name, symbol) = self.name_of(function);
        let kept = name.as_deref().is_some_and(names::says_cents);
        let calls: Vec<NodeId> = symbol
            .map_or_default(|symbol| self.nodes.uses(symbol).collect::<Vec<_>>())
            .into_iter()
            .filter_map(|used| {
                let (call, above) = self.nodes.above(used);
                let span = self.nodes.semantic.nodes().kind(used).span();
                matches!(above, AstKind::CallExpression(found) if found.callee.span() == span).then_some(call)
            })
            .collect();
        let mut every_caller_rounds = !calls.is_empty();
        for call in calls {
            let given = std::mem::take(&mut walk.given);
            let mut caller = Walk {
                seen: walk.seen.clone(),
                given,
                ..Walk::default()
            };
            self.up(&mut caller, call);
            walk.given = std::mem::take(&mut caller.given);
            every_caller_rounds &= caller.rounded && caller.sinks.is_empty();
            for mut sink in caller.sinks {
                sink.cents |= kept;
                walk.sinks.push(sink);
            }
        }
        if kept && !every_caller_rounds && name.is_some() {
            walk.add(Way::Kept, here);
        }
    }
}
