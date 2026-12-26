//! The TypeScript compiler's syntax tree, as the request-input rules walk it, read off the ESTree view. A `T` is a
//! node of that tree: a view node, or one of the parentheses around it (`level` of them), which the view drops and
//! the compiler keeps as nodes of their own. Parenthesized types are nodes of the view.
pub mod files;

use self::files::{Files, SideFile};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::{Node, Value, View};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::urls::values::string_value;
use crate::typescript::support::numbers::js_number;
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;

/// The parentheses around each expression, the innermost first.
pub type Parens = HashMap<(u32, u32), Vec<(u32, u32)>>;

pub struct Tree<'v> {
    pub view: &'v View,
    source: &'v str,
    parens: Parens,
    /// The files that declarations are followed into, and what answers where a name is declared.
    files: &'v Files,
    types: Option<&'v RefCell<Types>>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct T<'v> {
    pub node: Node<'v>,
    pub level: usize,
}

impl<'v> T<'v> {
    /// The node when no parenthesis wraps it here: what `ts.isX` tests.
    pub fn bare(self) -> Option<Node<'v>> {
        (self.level == 0).then_some(self.node)
    }

    pub fn is(self, kind: &str) -> bool {
        self.level == 0 && self.node.is(kind)
    }

    pub fn inner(self) -> T<'v> {
        T {
            node: self.node,
            level: 0,
        }
    }

    pub fn with_level(self, level: usize) -> T<'v> {
        T { node: self.node, level }
    }
}

fn inner_span(expression: Span) -> (u32, u32) {
    (expression.start, expression.end)
}

type Span = oxc_span::Span;

pub fn chain_inner(node: Node) -> Node {
    let mut current = node;
    while current.is("ChainExpression") {
        match current.node("expression") {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}

pub fn parens_of(semantic: &Semantic) -> Parens {
    let mut parens = Parens::new();
    let nodes = semantic.nodes();
    for node in nodes.iter() {
        let AstKind::ParenthesizedExpression(outermost) = node.kind() else {
            continue;
        };
        if matches!(nodes.parent_kind(node.id()), AstKind::ParenthesizedExpression(_)) {
            continue;
        }
        let inner = inner_span(outermost.expression.without_parentheses().span());
        let mut wrapper = Some(outermost);
        while let Some(found) = wrapper {
            parens
                .entry(inner)
                .or_default()
                .push((found.span.start, found.span.end));
            wrapper = if let oxc_ast::ast::Expression::ParenthesizedExpression(next) = &found.expression {
                Some(next)
            } else {
                None
            };
        }
    }
    for spans in parens.values_mut() {
        spans.sort_by_key(|(start, end)| (std::cmp::Reverse(*start), *end));
    }
    parens
}

impl<'v> Tree<'v> {
    pub fn of<'s: 'v>(context: &Context<'_, 's>, files: &'v Files) -> Option<Tree<'v>> {
        let (view, _) = context.estree?;
        Some(Tree {
            view,
            source: context.file.text,
            parens: parens_of(context.semantic),
            files,
            types: context.types,
        })
    }

    /// Whether a node is in the file being linted.
    pub fn is_own(&self, node: Node) -> bool {
        std::ptr::eq(self.view, node.view)
    }

    fn parens(&self, node: Node) -> Option<&Vec<(u32, u32)>> {
        let parens = if self.is_own(node) {
            Some(&self.parens)
        } else {
            self.files.holding(node).and_then(SideFile::parens)
        };
        parens?.get(&(node.start(), node.end()))
    }

    fn count(&self, node: Node) -> usize {
        self.parens(node).map_or(0, Vec::len)
    }

    /// The declaration the compiler finds for a name, in this file or in another one of the project.
    pub fn checked_declaration(&self, identifier: Node<'v>) -> Option<Node<'v>> {
        let types = &mut *self.types?.borrow_mut();
        if types.asks_types() {
            self.files.declaration_of(types, (self.view, self.source), identifier)
        } else {
            None
        }
    }

    /// The answer to a question about types, or the answer for "unknown" where nothing can be asked.
    pub fn ask<A: Default>(&self, question: impl FnOnce(&mut Types) -> A) -> A {
        self.types
            .map(|types| question(&mut types.borrow_mut()))
            .unwrap_or_default()
    }

    /// The node a field holds, as the compiler holds it: with its parentheses.
    pub fn slot(&self, node: Option<Node<'v>>) -> Option<T<'v>> {
        let node = chain_inner(node?);
        Some(T {
            node,
            level: self.count(node),
        })
    }

    pub fn field(&self, node: Node<'v>, key: &str) -> Option<T<'v>> {
        self.slot(node.node(key))
    }

    pub fn fields(&self, node: Node<'v>, key: &str) -> Vec<Option<T<'v>>> {
        node.list(key).into_iter().map(|item| self.slot(item)).collect()
    }

    pub fn span(&self, t: T) -> (u32, u32) {
        if t.level == 0 {
            return (t.node.start(), t.node.end());
        }
        self.parens(t.node)
            .and_then(|spans| spans.get(t.level - 1))
            .copied()
            .unwrap_or((t.node.start(), t.node.end()))
    }

    /// `getText()`.
    pub fn text(&self, t: T) -> &'v str {
        let (start, end) = self.span(t);
        let source = if self.is_own(t.node) {
            self.source
        } else {
            self.files.holding(t.node).map_or("", |file| &file.text)
        };
        &source[start as usize..end as usize]
    }

    /// The parent in the compiler's tree, where the view's parent is a node the compiler has too.
    pub fn parent(&self, t: T<'v>) -> Option<T<'v>> {
        if t.level < self.count(t.node) {
            return Some(T {
                node: t.node,
                level: t.level + 1,
            });
        }
        let parent = view_parent(t.node)?;
        Some(T { node: parent, level: 0 })
    }
}

/// The view's parent, past the chain node the compiler does not have.
pub fn view_parent(node: Node) -> Option<Node> {
    let mut parent = node.parent()?;
    while parent.is("ChainExpression") {
        parent = parent.parent()?;
    }
    Some(parent)
}

pub fn is_pa(node: Node) -> bool {
    node.is("MemberExpression") && !node.flag("computed")
}

/// The name text of a property access: the compiler keeps the `#` of a private name.
pub fn member_text(member: Node) -> Option<String> {
    let property = member.node("property")?;
    let name = property.name()?;
    Some(if property.is("PrivateIdentifier") {
        format!("#{name}")
    } else {
        name.into_owned()
    })
}

/// `ts.isStringLiteralLike(node) ? node.text : undefined`.
pub fn string_like(t: Option<T>) -> Option<String> {
    let node = t?.bare()?;
    if node.is("TemplateLiteral")
        && node
            .parent()
            .is_some_and(|parent| parent.is("TaggedTemplateExpression"))
    {
        return None;
    }
    string_value(Some(node))
}

/// `ts.isStringLiteral(node) ? node.text : undefined`: quotes, not a template.
pub fn string_literal(t: Option<T>) -> Option<String> {
    let node = t?.bare()?;
    if node.is("Literal") {
        string_value(Some(node))
    } else {
        None
    }
}

pub fn is_number(node: Node) -> bool {
    node.is("Literal") && matches!(node.get("value"), Value::Number(_)) && node.get("bigint") == Value::Null
}

pub fn is_bigint(node: Node) -> bool {
    node.is("Literal") && node.get("bigint") != Value::Null
}

pub fn is_boolean(node: Node) -> bool {
    node.is("Literal") && matches!(node.get("value"), Value::Bool(_))
}

/// `nameOf` of the request-input helpers.
pub fn name_of(t: Option<T>) -> Option<String> {
    let node = t?.bare()?;
    match node.kind() {
        "Identifier" => node.name().map(Cow::into_owned),
        "PrivateIdentifier" => node.name().map(|name| format!("#{name}")),
        "Literal" if is_number(node) => match node.get("value") {
            Value::Number(number) => Some(js_number(number)),
            _ => None,
        },
        "Literal" | "TemplateLiteral" => string_like(t),
        _ => None,
    }
}

/// A property key as a name: `nameOf(member.name)`, none for a computed key.
pub fn key_name(tree: &Tree, owner: Node) -> Option<String> {
    if owner.flag("computed") {
        return None;
    }
    name_of(tree.field(owner, "key"))
}

/// The value a table of names gives a name.
pub fn lookup(table: &[(&str, &str)], name: &str) -> Option<String> {
    table
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_string())
}
