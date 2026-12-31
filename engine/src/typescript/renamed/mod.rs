//! Source with every name, value, type declaration and piece of markup blanked, so that the copy detector finds copies
//! that differ only in those. Every line keeps its number.
pub mod command;
pub mod copies;
mod data;
mod gaps;
#[cfg(test)]
mod tests;

use super::{tree::Tree, with_parsed};
use gaps::Edit;
use oxc_ast::AstKind;
use oxc_ast::ast::{Declaration, ExportDefaultDeclarationKind, JSXAttributeItem, JSXAttributeValue, JSXExpression};
use oxc_ast::ast::{MethodDefinitionKind, TemplateElement};
use oxc_span::{GetSpan, Span};

const NAME: &str = "_ ";
const STRING: &str = "\"\" ";
const NUMBER: &str = "0 ";

struct Blanking<'t, 'a> {
    text: &'t str,
    tree: &'t Tree<'a>,
    drops_rows: bool,
    edits: Vec<Edit>,
}

/// What the compiler's scanner skips as white space, line ends included.
fn is_space(character: char) -> bool {
    matches!(character, '\t'..='\r' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200b}')
        || matches!(
            character,
            '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
        )
}

fn is_type_declaration(declaration: &Declaration) -> bool {
    matches!(
        declaration,
        Declaration::TSInterfaceDeclaration(_)
            | Declaration::TSTypeAliasDeclaration(_)
            | Declaration::TSEnumDeclaration(_)
            | Declaration::TSImportEqualsDeclaration(_)
    )
}

/// The compiler's token around a template part includes the backquote, `${` and `}` beside it.
fn template_token(element: &TemplateElement, first: bool) -> (Span, &'static str) {
    let close = if element.tail { 1 } else { 2 };
    let text = match (first, element.tail) {
        (true, true) => STRING,
        (true, false) => "`${",
        (false, false) => "}${",
        (false, true) => "}` ",
    };
    (Span::new(element.span.start - 1, element.span.end + close), text)
}

impl<'a> Blanking<'_, 'a> {
    fn put(&mut self, span: Span, text: &'static str) {
        self.edits.push(Edit {
            start: span.start,
            end: span.end,
            text,
        });
    }

    /// The node below `index` that covers exactly `span`.
    fn below(&self, index: u32, span: Span) -> Option<u32> {
        (index + 1..self.tree.nodes[index as usize].after).find(|node| self.tree.is_span(*node, span))
    }

    /// Whether the node is dropped whole, and the text the compiler gives it.
    fn dropped(&self, index: u32) -> Option<Span> {
        let node = &self.tree.nodes[index as usize];
        let span = Span::new(node.start, node.end);
        match node.kind {
            AstKind::ImportDeclaration(_)
            | AstKind::TSImportEqualsDeclaration(_)
            | AstKind::ExportNamedDeclaration(_)
            | AstKind::ExportFromDeclaration(_)
            | AstKind::ExportAllDeclaration(_)
            | AstKind::TSInterfaceDeclaration(_)
            | AstKind::TSTypeAliasDeclaration(_)
            | AstKind::TSEnumDeclaration(_)
            | AstKind::JSXClosingElement(_)
            | AstKind::JSXOpeningFragment(_)
            | AstKind::JSXClosingFragment(_) => Some(span),
            AstKind::ExportDeclaration(export) => is_type_declaration(&export.declaration).then_some(span),
            AstKind::ExportDefaultDeclaration(export) => matches!(
                export.declaration,
                ExportDefaultDeclarationKind::TSInterfaceDeclaration(_)
            )
            .then_some(span),
            AstKind::JSXText(_) => {
                let text = &self.text[span.start as usize..span.end as usize];
                let blank = text.len() - text.trim_start_matches(is_space).len();
                Some(Span::new(span.start + blank as u32, span.end))
            }
            AstKind::JSXExpressionContainer(_) | AstKind::JSXSpreadChild(_) => {
                let inner = self.tree.children(index).next();
                inner
                    .is_none_or(|inner| {
                        matches!(self.tree.kind(inner), AstKind::JSXEmptyExpression(_))
                            || data::is_simple(self.tree, inner)
                    })
                    .then_some(span)
            }
            AstKind::PropertyDefinition(field) => {
                self.data_field(index, field.value.as_ref().map(GetSpan::span), &field.decorators)
            }
            AstKind::AccessorProperty(field) => {
                self.data_field(index, field.value.as_ref().map(GetSpan::span), &field.decorators)
            }
            _ => None,
        }
    }

    /// The text of a field without a value, or with plain data as its value.
    fn data_field(&self, index: u32, value: Option<Span>, decorators: &[oxc_ast::ast::Decorator]) -> Option<Span> {
        if let Some(value) = value
            && !self
                .below(index, value)
                .is_some_and(|value| data::is_data_value(self.tree, value, self.drops_rows))
        {
            return None;
        }
        let node = &self.tree.nodes[index as usize];
        let start = decorators
            .iter()
            .fold(node.start, |start, decorator| start.min(decorator.span.start));
        Some(Span::new(start, node.end))
    }

    /// The token that stands for a name or a value.
    fn token(&self, index: u32) -> Option<(Span, &'static str)> {
        let node = &self.tree.nodes[index as usize];
        let span = Span::new(node.start, node.end);
        let parent = || self.tree.parent(index).map(|parent| self.tree.kind(parent));
        match node.kind {
            AstKind::IdentifierName(_)
            | AstKind::IdentifierReference(_)
            | AstKind::BindingIdentifier(_)
            | AstKind::LabelIdentifier(_)
            | AstKind::PrivateIdentifier(_) => Some((span, NAME)),
            AstKind::ThisExpression(_) => {
                let in_type = matches!(parent(), Some(AstKind::TSTypeQuery(_) | AstKind::TSQualifiedName(_)));
                in_type.then_some((span, NAME))
            }
            AstKind::TSThisParameter(parameter) => Some((parameter.this_span, NAME)),
            AstKind::TSGlobalDeclaration(declaration) => Some((declaration.global_span, NAME)),
            AstKind::ImportMeta(_) => Some((Span::new(span.end - "meta".len() as u32, span.end), NAME)),
            AstKind::NewTarget(_) => Some((Span::new(span.end - "target".len() as u32, span.end), NAME)),
            AstKind::TSIndexSignatureName(name) => {
                Some((Span::new(span.start, span.start + name.name.len() as u32), NAME))
            }
            AstKind::StringLiteral(_) => Some((span, STRING)),
            AstKind::NumericLiteral(_) | AstKind::BigIntLiteral(_) => Some((span, NUMBER)),
            AstKind::RegExpLiteral(_) => Some((span, "/_/ ")),
            AstKind::TemplateElement(element) => {
                let first = parent().is_some_and(|parent| parent.span().start + 1 == span.start);
                Some(template_token(element, first))
            }
            _ => None,
        }
    }

    /// Drops the markup of an opening tag; the code in its attributes stays.
    fn markup(&mut self, index: u32, pending: &mut Vec<u32>) {
        let AstKind::JSXOpeningElement(element) = self.tree.kind(index) else {
            return;
        };
        let mut cursor = element.span.start;
        for attribute in &element.attributes {
            let span = match attribute {
                JSXAttributeItem::SpreadAttribute(spread) => spread.argument.span(),
                JSXAttributeItem::Attribute(attribute) => match &attribute.value {
                    Some(JSXAttributeValue::ExpressionContainer(container))
                        if !matches!(container.expression, JSXExpression::EmptyExpression(_)) =>
                    {
                        container.expression.span()
                    }
                    _ => continue,
                },
            };
            let Some(code) = self
                .below(index, span)
                .filter(|code| !data::is_simple(self.tree, *code))
            else {
                continue;
            };
            self.put(Span::new(cursor, span.start), "");
            cursor = span.end;
            pending.push(code);
        }
        self.put(Span::new(cursor, element.span.end), "");
    }

    fn visit(&mut self) {
        let mut pending = vec![0];
        while let Some(index) = pending.pop() {
            let kind = self.tree.kind(index);
            if matches!(kind, AstKind::JSXOpeningElement(_)) {
                self.markup(index, &mut pending);
                continue;
            }
            if let Some(span) = self.dropped(index) {
                self.put(span, "");
                continue;
            }
            if data::is_literal(kind) && data::is_data_value(self.tree, index, self.drops_rows) {
                self.put(kind.span(), NUMBER);
                continue;
            }
            if let Some((span, text)) = self.token(index) {
                self.put(span, text);
            }
            let keyword =
                matches!(kind, AstKind::MethodDefinition(method) if method.kind == MethodDefinitionKind::Constructor);
            let decorators = match kind {
                AstKind::MethodDefinition(method) => method.decorators.len(),
                _ => 0,
            };
            let from = pending.len();
            pending.extend(
                self.tree
                    .children(index)
                    .enumerate()
                    .filter(|(at, _)| !(keyword && *at == decorators))
                    .map(|(_, child)| child),
            );
            pending[from..].reverse();
        }
    }
}

/// `drops_rows` also reads the calls and templates in the rows of a table as data.
pub fn normalized(text: &str, tree: &Tree, drops_rows: bool) -> String {
    let mut blanking = Blanking {
        text,
        tree,
        drops_rows,
        edits: Vec::new(),
    };
    blanking.visit();
    gaps::applied(text, blanking.edits)
}

/// The text of a file with its names and values blanked, or why it cannot be read.
pub fn blanked(path: &str, drops_rows: bool) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let whole = String::from_utf8_lossy(&bytes);
    let text = whole.strip_prefix('\u{feff}').unwrap_or(&whole);
    let mark = &whole[..whole.len() - text.len()];
    with_parsed(path, text, |file| {
        if file.panicked {
            return Err(file.errors.join("; "));
        }
        let blanked = normalized(text, &Tree::of(file.program), drops_rows);
        Ok(format!("{mark}{blanked}"))
    })
}
