use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, PropertyDefinition};
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;
use oxc_syntax::symbol::SymbolId;
use std::collections::HashMap;

#[derive(Default)]
struct Members {
    fields: HashMap<String, Vec<bool>>,
}

impl<'a> Visit<'a> for Members {
    fn visit_property_definition(&mut self, property: &PropertyDefinition<'a>) {
        if let Some(name) = property.key.static_name().and_then(|name| name.as_str().map(String::from)) {
            let fixed = property.readonly && property.value.as_ref().is_some_and(literal);
            self.fields.entry(name).or_default().push(fixed);
        }
        walk::walk_property_definition(self, property);
    }
}

pub struct Sizes<'s, 'a> {
    semantic: &'s Semantic<'a>,
    fields: HashMap<String, Vec<bool>>,
}

fn literal(expression: &Expression) -> bool {
    match expression.get_inner_expression() {
        Expression::NumericLiteral(number) => number.value >= 1.0 && number.value.fract() == 0.0,
        _ => false,
    }
}

fn constant(semantic: &Semantic, symbol: SymbolId) -> bool {
    let AstKind::VariableDeclarator(declarator) = semantic.symbol_declaration(symbol).kind() else { return false };
    semantic.scoping().symbol_flags(symbol).is_const_variable()
        && declarator.id.get_binding_identifier().is_some()
        && declarator.init.as_ref().is_some_and(literal)
}

impl<'s, 'a> Sizes<'s, 'a> {
    pub fn of(semantic: &'s Semantic<'a>, program: &oxc_ast::ast::Program<'a>) -> Self {
        let mut members = Members::default();
        members.visit_program(program);
        Sizes { semantic, fields: members.fields }
    }

    pub fn fixed(&self, symbol: SymbolId) -> bool {
        self.semantic.scoping().symbol_flags(symbol).is_const_variable()
    }

    fn whole(&self, expression: &Expression) -> bool {
        match expression.get_inner_expression() {
            Expression::Identifier(name) => {
                let symbol =
                    name.reference_id.get().and_then(|id| self.semantic.scoping().get_reference(id).symbol_id());
                symbol.is_some_and(|symbol| constant(self.semantic, symbol))
            }
            Expression::StaticMemberExpression(member) => {
                let owned = matches!(member.object, Expression::ThisExpression(_) | Expression::Identifier(_));
                owned && self.fields.get(member.property.name.as_str()).is_some_and(|fixed| fixed.as_slice() == [true])
            }
            other => literal(other),
        }
    }

    fn sized(&self, call: &CallExpression, at: usize) -> bool {
        let spread = call.arguments.iter().any(|argument| matches!(argument, Argument::SpreadElement(_)));
        let given = call.arguments.get(at).and_then(Argument::as_expression);
        !spread && call.arguments.len() == at + 1 && given.is_some_and(|size| self.whole(size))
    }

    fn called(&self, callee: NodeId, at: usize) -> bool {
        let nodes = self.semantic.nodes();
        let span = nodes.kind(callee).span();
        match nodes.parent_kind(callee) {
            AstKind::CallExpression(call) => call.callee.span() == span && self.sized(call, at),
            _ => false,
        }
    }

    pub fn function(&self, symbol: SymbolId, at: usize) -> bool {
        let mut calls = self.semantic.scoping().get_resolved_references(symbol).peekable();
        calls.peek().is_some() && calls.all(|reference| self.called(reference.node_id(), at))
    }

    pub fn method(&self, name: &str, at: usize) -> bool {
        let named = |kind: &AstKind| match kind {
            AstKind::StaticMemberExpression(member) => member.property.name == name,
            AstKind::PrivateFieldExpression(member) => format!("#{}", member.field.name) == name,
            _ => false,
        };
        let mut calls = self.semantic.nodes().iter().filter(|node| named(&node.kind())).peekable();
        calls.peek().is_some() && calls.all(|node| self.called(node.id(), at))
    }
}
