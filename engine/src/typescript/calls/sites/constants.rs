use super::{IMPORTED, Site};
use crate::context::calls::Constant;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, UnaryOperator};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

const DEEPEST: usize = 16;

impl<'a> Site<'_, 'a> {
    fn imported(&self, symbol: SymbolId) -> Option<(String, String)> {
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let name = match self.kind(declaration) {
            AstKind::ImportSpecifier(named) => named.imported.name().to_string(),
            AstKind::ImportDefaultSpecifier(_) => "default".to_string(),
            _ => return None,
        };
        let AstKind::ImportDeclaration(import) = self.kind(self.semantic.nodes().parent_id(declaration)) else {
            return None;
        };
        Some((import.source.value.as_str()?.to_string(), name))
    }

    pub fn constant(&self, expression: &Expression<'a>) -> Option<Constant> {
        self.constant_within(expression, 0)
    }

    fn constant_within(&self, expression: &Expression<'a>, depth: usize) -> Option<Constant> {
        if depth > DEEPEST {
            return None;
        }
        let expression = expression.get_inner_expression();
        match expression {
            Expression::BooleanLiteral(it) => Some(it.value.to_string().into()),
            Expression::NullLiteral(_) => Some("null".to_string().into()),
            Expression::NumericLiteral(_) | Expression::StringLiteral(_) | Expression::BigIntLiteral(_) => {
                let span = expression.span();
                Some(self.file.slice(span.start, span.end).to_string().into())
            }
            Expression::TemplateLiteral(it) if it.expressions.is_empty() => {
                Some(self.file.slice(it.span.start, it.span.end).to_string().into())
            }
            Expression::UnaryExpression(it) if it.operator == UnaryOperator::UnaryNegation => {
                let inner = self.constant_within(&it.argument, depth + 1)?;
                inner
                    .starts_with(|first: char| first.is_ascii_digit())
                    .then(|| format!("-{inner}").into())
            }
            Expression::UnaryExpression(it) if it.operator == UnaryOperator::Void => {
                Some("undefined".to_string().into())
            }
            Expression::Identifier(id) => self.named(expression, &id.name, depth),
            Expression::StaticMemberExpression(member) => {
                let object = self.symbol(&member.object)?;
                if let Some((source, name)) = self.imported(object) {
                    let property = &member.property.name;
                    return Some(format!("{IMPORTED}{source}{IMPORTED}{name}{IMPORTED}{property}").into());
                }
                let declaration = self.semantic.scoping().symbol_declaration(object);
                let AstKind::TSEnumDeclaration(listed) = self.kind(declaration) else {
                    return None;
                };
                let scoping = self.semantic.scoping();
                let declared = if scoping.symbol_scope_id(object) == scoping.root_scope_id() {
                    self.relative.to_string()
                } else {
                    format!("{}:{}", self.relative, listed.span.start)
                };
                Some(Constant::member(
                    format!("{}.{}", listed.id.name, member.property.name),
                    declared,
                ))
            }
            _ => None,
        }
    }

    /// What a `const` that the expression names was given.
    pub fn given(&self, expression: &Expression<'a>) -> Option<&Expression<'a>> {
        let declaration = self.semantic.scoping().symbol_declaration(self.symbol(expression)?);
        let AstKind::VariableDeclarator(declarator) = self.kind(declaration) else {
            return None;
        };
        let parent = self.kind(self.semantic.nodes().parent_id(declaration));
        let AstKind::VariableDeclaration(variables) = parent else {
            return None;
        };
        let fixed = variables.kind.is_const() && matches!(declarator.id, BindingPattern::BindingIdentifier(_));
        declarator.init.as_ref().filter(|_| fixed)
    }

    fn named(&self, expression: &Expression<'a>, name: &str, depth: usize) -> Option<Constant> {
        let Some(symbol) = self.symbol(expression) else {
            return (name == "undefined").then(|| name.to_string().into());
        };
        if let Some((source, imported)) = self.imported(symbol) {
            return Some(format!("{IMPORTED}{source}{IMPORTED}{imported}").into());
        }
        self.constant_within(self.given(expression)?, depth + 1)
    }
}
