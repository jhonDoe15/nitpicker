use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, CallExpression, Class, ClassElement, Expression, IdentifierReference, Program, PropertyDefinition,
    PropertyKey, Statement, StaticMemberExpression, TSAccessibility,
};
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;
use oxc_syntax::symbol::SymbolId;

pub struct Sizes<'s, 'a> {
    semantic: &'s Semantic<'a>,
    module: bool,
}

fn literal(expression: &Expression) -> bool {
    match expression.get_inner_expression() {
        Expression::NumericLiteral(number) => number.value >= 1.0 && number.value.fract() == 0.0,
        _ => false,
    }
}

fn only_field<'c, 'a>(class: &'c Class<'a>, name: &str) -> Option<&'c PropertyDefinition<'a>> {
    let named = |key: &PropertyKey| key.static_name().is_some_and(|it| it.as_str() == Some(name));
    let mut fields = class
        .body
        .body
        .iter()
        .filter(|element| element.property_key().is_some_and(named));
    match (fields.next(), fields.next()) {
        (Some(ClassElement::PropertyDefinition(field)), None) => Some(field),
        _ => None,
    }
}

fn fixed(field: &PropertyDefinition) -> bool {
    field.readonly && field.type_annotation.is_none() && field.value.as_ref().is_some_and(literal)
}

fn constant(semantic: &Semantic, symbol: SymbolId) -> bool {
    let AstKind::VariableDeclarator(declarator) = semantic.symbol_declaration(symbol).kind() else {
        return false;
    };
    semantic.scoping().symbol_flags(symbol).is_const_variable()
        && declarator.id.get_binding_identifier().is_some()
        && declarator.init.as_ref().is_some_and(literal)
}

impl<'s, 'a> Sizes<'s, 'a> {
    pub fn of(semantic: &'s Semantic<'a>, program: &Program<'a>) -> Self {
        Sizes {
            semantic,
            module: program.body.iter().any(Statement::is_module_declaration),
        }
    }

    pub fn fixed(&self, symbol: SymbolId) -> bool {
        self.semantic.scoping().symbol_flags(symbol).is_const_variable()
    }

    fn class_of_this(&self, this: NodeId) -> Option<&'s Class<'a>> {
        let nodes = self.semantic.nodes();
        for (id, kind) in nodes.ancestor_ids(this).map(|id| (id, nodes.kind(id))) {
            match kind {
                AstKind::Class(class) => return Some(class),
                AstKind::Function(_) if !matches!(nodes.parent_kind(id), AstKind::MethodDefinition(_)) => return None,
                _ => {}
            }
        }
        None
    }

    fn field(&self, member: &StaticMemberExpression<'a>) -> bool {
        let name = member.property.name.as_str();
        match &member.object {
            Expression::ThisExpression(this) => {
                let class = self.class_of_this(this.node_id.get());
                class.is_some_and(|class| {
                    only_field(class, name)
                        .is_some_and(|field| fixed(field) && field.accessibility == Some(TSAccessibility::Private))
                })
            }
            Expression::Identifier(owner) => {
                let symbol = self.symbol(owner);
                let class = symbol.map(|symbol| self.semantic.symbol_declaration(symbol).kind());
                let Some(AstKind::Class(class)) = class else {
                    return false;
                };
                only_field(class, name).is_some_and(|field| fixed(field) && field.r#static)
            }
            _ => false,
        }
    }

    fn symbol(&self, name: &IdentifierReference) -> Option<SymbolId> {
        name.reference_id
            .get()
            .and_then(|id| self.semantic.scoping().get_reference(id).symbol_id())
    }

    fn whole(&self, expression: &Expression) -> bool {
        match expression.get_inner_expression() {
            Expression::Identifier(name) => self.symbol(name).is_some_and(|symbol| constant(self.semantic, symbol)),
            Expression::StaticMemberExpression(member) => self.field(member),
            other => literal(other),
        }
    }

    fn sized(&self, call: &CallExpression, at: usize) -> bool {
        let spread = call
            .arguments
            .iter()
            .any(|argument| matches!(argument, Argument::SpreadElement(_)));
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
        let scoping = self.semantic.scoping();
        if !self.module && scoping.symbol_scope_id(symbol) == scoping.root_scope_id() {
            return false;
        }
        let mut calls = scoping.get_resolved_references(symbol).peekable();
        calls.peek().is_some() && calls.all(|reference| self.called(reference.node_id(), at))
    }

    pub fn method(&self, name: &str, at: usize) -> bool {
        let named = |kind: &AstKind| match kind {
            AstKind::StaticMemberExpression(member) => member.property.name == name,
            AstKind::PrivateFieldExpression(member) => format!("#{}", member.field.name) == name,
            AstKind::ComputedMemberExpression(member) => member.static_property_name().is_some_and(|it| it == name),
            AstKind::BindingProperty(property) => {
                property.key.static_name().is_some_and(|it| it.as_str() == Some(name))
            }
            _ => false,
        };
        let mut calls = self
            .semantic
            .nodes()
            .iter()
            .filter(|node| named(&node.kind()))
            .peekable();
        calls.peek().is_some() && calls.all(|node| self.called(node.id(), at))
    }
}
