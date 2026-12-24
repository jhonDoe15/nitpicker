use super::{IMPORTED, Site};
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

    pub fn constant(&self, expression: &Expression<'a>) -> Option<String> {
        self.constant_within(expression, 0)
    }

    fn constant_within(&self, expression: &Expression<'a>, depth: usize) -> Option<String> {
        if depth > DEEPEST {
            return None;
        }
        let expression = expression.get_inner_expression();
        match expression {
            Expression::BooleanLiteral(it) => Some(it.value.to_string()),
            Expression::NullLiteral(_) => Some("null".to_string()),
            Expression::NumericLiteral(_) | Expression::StringLiteral(_) | Expression::BigIntLiteral(_) => {
                let span = expression.span();
                Some(self.file.slice(span.start, span.end).to_string())
            }
            Expression::TemplateLiteral(it) if it.expressions.is_empty() => {
                Some(self.file.slice(it.span.start, it.span.end).to_string())
            }
            Expression::UnaryExpression(it) if it.operator == UnaryOperator::UnaryNegation => {
                let inner = self.constant_within(&it.argument, depth + 1)?;
                inner.starts_with(|first: char| first.is_ascii_digit()).then(|| format!("-{inner}"))
            }
            Expression::UnaryExpression(it) if it.operator == UnaryOperator::Void => Some("undefined".to_string()),
            Expression::Identifier(id) => self.named(expression, &id.name, depth),
            Expression::StaticMemberExpression(member) => {
                let object = self.symbol(&member.object)?;
                if let Some((source, name)) = self.imported(object) {
                    let property = &member.property.name;
                    return Some(format!("{IMPORTED}{source}{IMPORTED}{name}{IMPORTED}{property}"));
                }
                let declaration = self.semantic.scoping().symbol_declaration(object);
                let AstKind::TSEnumDeclaration(listed) = self.kind(declaration) else { return None };
                Some(format!("{}.{}", listed.id.name, member.property.name))
            }
            _ => None,
        }
    }

    /// What a `const` that the expression names was given.
    pub fn given(&self, expression: &Expression<'a>) -> Option<&Expression<'a>> {
        let declaration = self.semantic.scoping().symbol_declaration(self.symbol(expression)?);
        let AstKind::VariableDeclarator(declarator) = self.kind(declaration) else { return None };
        let parent = self.kind(self.semantic.nodes().parent_id(declaration));
        let AstKind::VariableDeclaration(variables) = parent else { return None };
        let fixed = variables.kind.is_const() && matches!(declarator.id, BindingPattern::BindingIdentifier(_));
        declarator.init.as_ref().filter(|_| fixed)
    }

    fn named(&self, expression: &Expression<'a>, name: &str, depth: usize) -> Option<String> {
        let Some(symbol) = self.symbol(expression) else {
            return (name == "undefined").then(|| name.to_string());
        };
        if let Some((source, imported)) = self.imported(symbol) {
            return Some(format!("{IMPORTED}{source}{IMPORTED}{imported}"));
        }
        self.constant_within(self.given(expression)?, depth + 1)
    }
}
