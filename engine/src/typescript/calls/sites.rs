use super::uses;
use crate::context::calls::{Argument, Call, Catch};
use crate::typescript::ParsedFile;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, Statement, TryStatement, UnaryOperator};
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::{GetSpan, Span};

pub const IMPORTED: char = '\u{0}';

pub struct Site<'s, 'a> {
    pub file: &'s ParsedFile<'a>,
    pub semantic: &'s Semantic<'a>,
    pub relative: &'s str,
    pub test: bool,
}

pub fn is_wrapper(kind: AstKind) -> bool {
    matches!(
        kind,
        AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ChainExpression(_)
    )
}

impl<'a> Site<'_, 'a> {
    pub fn kind(&self, node: NodeId) -> AstKind<'a> {
        self.semantic.nodes().kind(node)
    }

    pub fn up(&self, node: NodeId) -> (NodeId, NodeId) {
        let mut child = node;
        loop {
            let parent = self.semantic.nodes().parent_id(child);
            if parent == child || !is_wrapper(self.kind(parent)) {
                return (child, parent);
            }
            child = parent;
        }
    }

    pub fn line(&self, span: Span) -> usize {
        self.file.lines.line(span.start) as usize
    }

    pub fn symbol(&self, expression: &Expression<'a>) -> Option<SymbolId> {
        let Expression::Identifier(id) = expression.get_inner_expression() else { return None };
        self.semantic.scoping().get_reference(id.reference_id.get()?).symbol_id()
    }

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
                let inner = self.constant(&it.argument)?;
                inner.starts_with(|first: char| first.is_ascii_digit()).then(|| format!("-{inner}"))
            }
            Expression::UnaryExpression(it) if it.operator == UnaryOperator::Void => Some("undefined".to_string()),
            Expression::Identifier(id) => self.named(expression, &id.name),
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

    fn named(&self, expression: &Expression<'a>, name: &str) -> Option<String> {
        let Some(symbol) = self.symbol(expression) else {
            return (name == "undefined").then(|| name.to_string());
        };
        if let Some((source, imported)) = self.imported(symbol) {
            return Some(format!("{IMPORTED}{source}{IMPORTED}{imported}"));
        }
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::VariableDeclarator(declarator) = self.kind(declaration) else { return None };
        let parent = self.kind(self.semantic.nodes().parent_id(declaration));
        let AstKind::VariableDeclaration(variables) = parent else { return None };
        let fixed = variables.kind.is_const() && matches!(declarator.id, BindingPattern::BindingIdentifier(_));
        fixed.then(|| declarator.init.as_ref().and_then(|value| self.constant(value)))?
    }

    fn derived(&self, expression: &Expression<'a>, others: &[Option<SymbolId>]) -> Option<Argument> {
        let mut current = expression.get_inner_expression();
        let mut path = Vec::new();
        while let Expression::StaticMemberExpression(member) = current {
            path.push(member.property.name.to_string());
            current = member.object.get_inner_expression();
        }
        let root = self.symbol(current)?;
        let from = others.iter().position(|other| *other == Some(root))?;
        path.reverse();
        (!path.is_empty()).then_some(Argument::Derived { from, path })
    }

    fn arguments(&self, call: &CallExpression<'a>) -> Vec<Argument> {
        let symbols: Vec<Option<SymbolId>> = call
            .arguments
            .iter()
            .map(|argument| argument.as_expression().and_then(|value| self.symbol(value)))
            .collect();
        call.arguments
            .iter()
            .map(|argument| match argument.as_expression() {
                None => Argument::Spread,
                Some(value) => match self.constant(value) {
                    Some(value) => Argument::Constant { value },
                    None => self.derived(value, &symbols).unwrap_or(Argument::Opaque),
                },
            })
            .collect()
    }

    pub fn caller(&self, node: NodeId) -> String {
        for ancestor in self.semantic.nodes().ancestor_ids(node) {
            match self.kind(ancestor) {
                AstKind::Function(function) => {
                    if let Some(id) = &function.id {
                        return id.name.to_string();
                    }
                }
                AstKind::VariableDeclarator(declarator) => {
                    let callable = declarator.init.as_ref().is_some_and(|value| {
                        let value = value.get_inner_expression();
                        matches!(value, Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))
                    });
                    if let (true, BindingPattern::BindingIdentifier(id)) = (callable, &declarator.id) {
                        return id.name.to_string();
                    }
                }
                AstKind::MethodDefinition(method) => {
                    let span = method.key.span();
                    return self.file.slice(span.start, span.end).to_string();
                }
                _ => {}
            }
        }
        String::new()
    }

    fn handled(&self, statement: &TryStatement<'a>, call: Span) -> Option<Catch> {
        let handler = statement.handler.as_ref()?;
        let body = &statement.block.body;
        let mut caught = Catch {
            only: body.len() == 1 && body[0].span().contains_inclusive(call),
            ..Catch::default()
        };
        for inner in &handler.body.body {
            match inner {
                Statement::ReturnStatement(it) if caught.substitute.is_none() => {
                    let value = it.argument.as_ref();
                    caught.substitute = value.and_then(|value| self.substitute(value));
                    caught.other |= value.is_some() && caught.substitute.is_none();
                }
                Statement::ThrowStatement(_) => caught.rethrows = true,
                _ => caught.other = true,
            }
        }
        Some(caught)
    }

    pub fn substitute(&self, value: &Expression<'a>) -> Option<String> {
        match value.get_inner_expression() {
            Expression::ArrayExpression(list) if list.elements.is_empty() => Some("[]".to_string()),
            Expression::ObjectExpression(object) if object.properties.is_empty() => Some("{}".to_string()),
            other => self.constant(other),
        }
    }

    fn catch(&self, node: NodeId) -> Option<Catch> {
        let span = self.kind(node).span();
        let mut child = node;
        for ancestor in self.semantic.nodes().ancestor_ids(node) {
            match self.kind(ancestor) {
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => return None,
                AstKind::TryStatement(statement) if self.kind(child).span() == statement.block.span => {
                    if let Some(found) = self.handled(statement, span) {
                        return Some(found);
                    }
                }
                _ => {}
            }
            child = ancestor;
        }
        None
    }

    pub fn call(&self, node: NodeId, call: &CallExpression<'a>) -> Call {
        let (uses, promised) = uses::of(self, node);
        Call {
            file: self.relative.to_string(),
            line: self.line(call.span),
            caller: self.caller(node),
            test: self.test,
            args: self.arguments(call),
            uses,
            catch: promised.or_else(|| self.catch(node)),
        }
    }
}
