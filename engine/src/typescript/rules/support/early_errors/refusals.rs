//! More syntax oxc accepts that the TypeScript parser refuses: a private name in an optional chain, a `for` head that
//! starts with the word `let` but is no declaration, which TypeScript always reads as one, source phase imports,
//! a class member named `constructor` with escapes in the name, and `||` written after `??` without parentheses,
//! where TypeScript groups `(a ?? b) || c` and oxc recovers with `a ?? (b || c)`.
use oxc_ast::ast::{
    AccessorProperty, Expression, ForInStatement, ForOfStatement, ForStatement, ForStatementInit, ForStatementLeft,
    ImportDeclaration, ImportExpression, ImportPhase, LogicalExpression, LogicalOperator, MethodDefinition,
    PrivateFieldExpression, Program, PropertyDefinition, PropertyKey,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;

/// Whether the file holds any of them.
pub fn refused(program: &Program, text: &str) -> bool {
    let mut check = Refusals { text, refused: false };
    check.visit_program(program);
    check.refused
}

struct Refusals<'t> {
    text: &'t str,
    refused: bool,
}

/// Whether an optional link comes before this point of a chain: parentheses end the chain.
fn optional_before(expression: &Expression) -> bool {
    match expression {
        Expression::StaticMemberExpression(member) => member.optional || optional_before(&member.object),
        Expression::ComputedMemberExpression(member) => member.optional || optional_before(&member.object),
        Expression::PrivateFieldExpression(member) => member.optional || optional_before(&member.object),
        Expression::CallExpression(call) => call.optional || optional_before(&call.callee),
        Expression::TSNonNullExpression(asserted) => optional_before(&asserted.expression),
        _ => false,
    }
}

/// An identifier's text with its `\\uXXXX` and `\\u{...}` escapes read.
fn unescaped(raw: &str) -> Option<String> {
    let mut found = String::new();
    let mut rest = raw;
    while let Some(at) = rest.find('\\') {
        found.push_str(&rest[..at]);
        let after = rest[at..].strip_prefix("\\u")?;
        let (hex, tail) = match after.strip_prefix('{') {
            Some(braced) => braced.split_once('}')?,
            None => (after.get(..4)?, after.get(4..)?),
        };
        found.push(char::from_u32(u32::from_str_radix(hex, 16).ok()?)?);
        rest = tail;
    }
    found.push_str(rest);
    Some(found)
}

impl Refusals<'_> {
    /// A member name written with escapes that spells `constructor`.
    fn escaped_constructor(&self, key: &PropertyKey) -> bool {
        let PropertyKey::StaticIdentifier(name) = key else {
            return false;
        };
        name.name == "constructor" && name.span.source_text(self.text) != "constructor"
    }

    /// A head that TypeScript reads as a `let` declaration: the word `let` first, and not the plain name `let`.
    fn let_head(&self, start: u32, plain_name: bool) -> bool {
        let rest = self.text.get(start as usize..).unwrap_or_default();
        let word = rest
            .strip_prefix("let")
            .is_some_and(|after| !after.starts_with(|next: char| next == '_' || next == '$' || next.is_alphanumeric()));
        (word && !plain_name) || Self::escaped_let(rest)
    }

    /// A head whose first word spells `let` with escapes: TypeScript refuses it whatever follows.
    fn escaped_let(rest: &str) -> bool {
        let raw: String = rest
            .chars()
            .take_while(|next| next.is_alphanumeric() || matches!(next, '_' | '$' | '\\' | '{' | '}'))
            .collect();
        raw.contains('\\') && unescaped(&raw).as_deref() == Some("let")
    }
}

impl<'a> Visit<'a> for Refusals<'_> {
    fn visit_private_field_expression(&mut self, it: &PrivateFieldExpression<'a>) {
        self.refused |= it.optional || optional_before(&it.object);
        walk::walk_private_field_expression(self, it);
    }

    fn visit_logical_expression(&mut self, it: &LogicalExpression<'a>) {
        self.refused |= it.operator == LogicalOperator::Coalesce
            && matches!(&it.right, Expression::LogicalExpression(right) if right.operator == LogicalOperator::Or);
        walk::walk_logical_expression(self, it);
    }

    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        if let Some(init) = it
            .init
            .as_ref()
            .filter(|init| !matches!(init, ForStatementInit::VariableDeclaration(_)))
        {
            self.refused |= self.let_head(init.span().start, matches!(init, ForStatementInit::Identifier(_)));
        }
        walk::walk_for_statement(self, it);
    }

    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        if !matches!(it.left, ForStatementLeft::VariableDeclaration(_)) {
            self.refused |= self.let_head(it.left.span().start, false);
        }
        walk::walk_for_in_statement(self, it);
    }

    fn visit_method_definition(&mut self, it: &MethodDefinition<'a>) {
        self.refused |= self.escaped_constructor(&it.key);
        walk::walk_method_definition(self, it);
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        self.refused |= self.escaped_constructor(&it.key);
        walk::walk_property_definition(self, it);
    }

    fn visit_accessor_property(&mut self, it: &AccessorProperty<'a>) {
        self.refused |= self.escaped_constructor(&it.key);
        walk::walk_accessor_property(self, it);
    }

    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        if !matches!(it.left, ForStatementLeft::VariableDeclaration(_)) {
            let rest = self.text.get(it.left.span().start as usize..).unwrap_or_default();
            self.refused |= Self::escaped_let(rest);
        }
        walk::walk_for_of_statement(self, it);
    }

    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        self.refused |= it.phase == Some(ImportPhase::Source);
        walk::walk_import_declaration(self, it);
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        self.refused |= it.phase == Some(ImportPhase::Source);
        walk::walk_import_expression(self, it);
    }
}
