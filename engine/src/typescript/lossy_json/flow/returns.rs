//! Where the result of a function goes, and what a parameter of one does with a value.
use super::{Flow, MAX_FRAMES, Use, all};
use crate::typescript::lossy_json::project::{File, Top};
use crate::typescript::lossy_json::reads::sites::props::{LOADERS, page};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Expression, FormalParameters, MethodDefinitionKind, ObjectPropertyKind, TSAccessibility, UnaryOperator,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use std::cell::RefCell;

impl<'f, 'b> Flow<'f, 'b> {
    /// `if (!value.member) return value;` returns no member that would have to be anything.
    fn without(&self, id: NodeId, path: &[String]) -> bool {
        let Some(name) = path.last() else { return false };
        let nodes = self.file.nodes.semantic.nodes();
        let at = nodes.kind(id).span();
        nodes.ancestor_kinds(id).any(|kind| match kind {
            AstKind::IfStatement(found) if found.consequent.span().contains_inclusive(at) => {
                let tested = match found.test.get_inner_expression() {
                    Expression::UnaryExpression(not) if not.operator == UnaryOperator::LogicalNot => &not.argument,
                    Expression::BinaryExpression(same) if same.right.is_null_or_undefined() => &same.left,
                    _ => return false,
                };
                let text = self.file.nodes.text(tested.span());
                text.ends_with(&format!(".{name}"))
            }
            _ => false,
        })
    }

    pub(super) fn returned(&self, id: NodeId, path: &[String]) -> Use {
        if self.without(id, path) {
            return Use::Silent;
        }
        match self.file.nodes.function(id) {
            Some(function) => self.result(function, path),
            None => self.gone(),
        }
    }

    /// The function gives the value back.
    pub fn result(&self, function: NodeId, path: &[String]) -> Use {
        if let Some((entered, results)) = self.frame
            && entered == function
        {
            results.borrow_mut().push(path.to_vec());
            return Use::Silent;
        }
        if let Some(used) = self.loaded(function, path) {
            return used;
        }
        let nodes = self.file.nodes.semantic.nodes();
        let (holder, kind) = self.file.nodes.above(function);
        if self.is_selected(holder) {
            return Use::Silent;
        }
        match kind {
            AstKind::CallExpression(call) => {
                let name = match call.callee.get_inner_expression() {
                    Expression::StaticMemberExpression(member) => member.property.name.as_str(),
                    Expression::Identifier(name) => name.name.as_str(),
                    _ => return self.gone(),
                };
                match name {
                    "then" | "map" | "flatMap" | "useMemo" | "useCallback" | "from" => self.node(holder, path),
                    "useState" => self.node(holder, path),
                    "filter" | "find" | "some" | "every" | "sort" | "toSorted" | "forEach" | "findIndex" => Use::Silent,
                    _ => self.gone(),
                }
            }
            AstKind::VariableDeclarator(declarator) => {
                let exported = nodes.ancestor_kinds(holder).any(|kind| {
                    matches!(
                        kind,
                        AstKind::ExportDeclaration(_) | AstKind::ExportDefaultDeclaration(_)
                    )
                });
                match declarator
                    .id
                    .get_binding_identifier()
                    .and_then(|name| name.symbol_id.get())
                {
                    Some(symbol) if !exported => self.callers(symbol, path),
                    _ => self.gone(),
                }
            }
            AstKind::MethodDefinition(method) if method.kind == MethodDefinitionKind::Method => {
                let private =
                    method.accessibility == Some(TSAccessibility::Private) || method.key.is_private_identifier();
                match method.key.name().and_then(|name| name.into_cow_str()) {
                    Some(name) if private => self.method_callers(holder, &name, path),
                    _ => self.gone(),
                }
            }
            _ => match nodes.kind(function) {
                AstKind::Function(declared) => {
                    let exported = matches!(
                        kind,
                        AstKind::ExportDeclaration(_) | AstKind::ExportDefaultDeclaration(_)
                    );
                    match declared.id.as_ref().and_then(|id| id.symbol_id.get()) {
                        Some(symbol) if !exported && declared.is_declaration() => self.callers(symbol, path),
                        _ => self.gone(),
                    }
                }
                _ => self.gone(),
            },
        }
    }

    /// The `queryFn` of a query hook whose `select` makes of the answer what the caller gets.
    fn is_selected(&self, property: NodeId) -> bool {
        let AstKind::ObjectProperty(queried) = self.file.nodes.semantic.nodes().kind(property) else {
            return false;
        };
        let AstKind::ObjectExpression(options) = self.file.nodes.above(property).1 else {
            return false;
        };
        queried.key.is_specific_static_name("queryFn")
            && options.properties.iter().any(|each| {
                matches!(each, ObjectPropertyKind::ObjectProperty(other) if other.key.is_specific_static_name("select"))
            })
    }

    /// The `props` that a page's loader returns arrive in the page, as far as the value was flattened for them.
    fn loaded(&self, function: NodeId, path: &[String]) -> Option<Use> {
        let (first, prop) = path.split_first()?;
        if first != "props" || prop.is_empty() {
            return None;
        }
        let name = match self.file.nodes.semantic.nodes().kind(function) {
            AstKind::Function(found) => found.id.as_ref().map(|id| id.name.as_str()),
            _ => match self.file.nodes.above(function).1 {
                AstKind::VariableDeclarator(declarator) => {
                    declarator.id.get_binding_identifier().map(|id| id.name.as_str())
                }
                _ => None,
            },
        }?;
        if !LOADERS.contains(&name) {
            return None;
        }
        let page = page(self.file)?;
        Some(self.named_function(page, 0, prop, None))
    }

    /// Every use of a function that only this file can call.
    fn callers(&self, symbol: SymbolId, path: &[String]) -> Use {
        let uses: Vec<NodeId> = self.file.nodes.uses(symbol).collect();
        if uses.is_empty() {
            return self.gone();
        }
        all(uses.into_iter().map(|reference| {
            let (call, kind) = self.file.nodes.above(reference);
            let span = self.file.nodes.semantic.nodes().kind(reference).span();
            match kind {
                AstKind::CallExpression(found) if found.callee.span() == span => self.node(call, path).min(Use::Needed),
                _ if self.is_selected(call) => Use::Silent,
                _ => self.gone(),
            }
        }))
    }

    fn method_callers(&self, method: NodeId, name: &str, path: &[String]) -> Use {
        let nodes = self.file.nodes.semantic.nodes();
        let Some(class) = nodes
            .ancestor_kinds(method)
            .find(|kind| matches!(kind, AstKind::Class(_)))
        else {
            return self.gone();
        };
        let mut calls = Vec::new();
        for (id, kind) in self.file.nodes.within(class.span()) {
            if let AstKind::StaticMemberExpression(member) = kind
                && member.property.name == name
                && matches!(member.object, Expression::ThisExpression(_))
            {
                calls.push(self.file.nodes.above(id).0);
            }
        }
        if calls.is_empty() {
            return self.gone();
        }
        all(calls.into_iter().map(|call| self.node(call, path).min(Use::Needed)))
    }

    /// Follows the parameter at `at` of a function of `file`, and then its results from the call.
    pub(super) fn enter(
        &self,
        file: &File,
        function: NodeId,
        params: &FormalParameters,
        at: usize,
        path: &[String],
        call: Option<NodeId>,
    ) -> Use {
        if self.depth >= MAX_FRAMES {
            return self.gone();
        }
        let results = RefCell::new(Vec::new());
        let used = {
            let inner = Flow {
                file,
                trail: self.trail,
                kind: self.kind,
                copied: self.copied,
                frame: Some((function, &results)),
                depth: self.depth + 1,
                via: call.map_or(self.via, |call| {
                    self.file.nodes.semantic.nodes().kind(call).span().start
                }),
            };
            match params.items.get(at) {
                Some(parameter) => inner.pattern(&parameter.pattern, path),
                None => Use::Silent,
            }
        };
        let Some(call) = call else { return used };
        let results = results.into_inner();
        all(std::iter::once(used).chain(results.into_iter().map(|path| self.node(call, &path))))
    }

    /// A function of this file or another, entered with the value as its argument at `at`.
    pub(super) fn into(
        &self,
        file: &File,
        found: Top,
        at: usize,
        path: &[String],
        call: Option<NodeId>,
    ) -> Option<Use> {
        let callable = |span: oxc_span::Span| {
            file.nodes
                .within(span)
                .find(|(_, kind)| matches!(kind, AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)))
        };
        let span = match found {
            Top::Function(function) => function.span,
            other => match other.value()?.get_inner_expression() {
                value @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)) => value.span(),
                _ => return None,
            },
        };
        match callable(span)? {
            (id, AstKind::Function(function)) => {
                function.body.as_ref()?;
                Some(self.enter(file, id, &function.params, at, path, call))
            }
            (id, AstKind::ArrowFunctionExpression(arrow)) => Some(self.enter(file, id, &arrow.params, at, path, call)),
            _ => None,
        }
    }
}
