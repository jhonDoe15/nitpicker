use super::super::things::{Callable, Indexed, World, first_binding};
use crate::typescript::value_flow::Module;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, Expression, VariableDeclarator};
use oxc_semantic::{ScopeId, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct Taint<'a> {
    symbols: HashSet<SymbolId>,
    paths: HashSet<&'a str>,
    references: Vec<(u32, SymbolId)>,
    members: Vec<(u32, &'a str)>,
}

struct Made<'a> {
    from: Span,
    symbols: Vec<SymbolId>,
    path: Option<&'a str>,
}

#[derive(Default)]
struct Users<'a> {
    by_symbol: HashMap<SymbolId, Vec<usize>>,
    by_path: HashMap<&'a str, Vec<usize>>,
}

fn result_of_a_query(value: &Expression) -> bool {
    matches!(value.get_inner_expression(), Expression::AwaitExpression(_))
}

fn declaration<'a>(declarator: &VariableDeclarator<'a>) -> Option<Made<'a>> {
    let init = declarator.init.as_ref().filter(|init| !result_of_a_query(init))?;
    let ids = declarator.id.get_binding_identifiers();
    Some(Made {
        from: init.span(),
        symbols: ids.iter().filter_map(|id| id.symbol_id.get()).collect(),
        path: None,
    })
}

fn assignment<'a>(current: &Module<'a>, scope: ScopeId, assigned: &AssignmentExpression<'a>) -> Option<Made<'a>> {
    if result_of_a_query(&assigned.right) {
        return None;
    }
    let span = assigned.left.span();
    let target = current.text.get(span.start as usize..span.end as usize)?;
    let id = match &assigned.left {
        AssignmentTarget::AssignmentTargetIdentifier(id) => Some(id.name),
        _ => None,
    };
    let scoping = current.semantic.scoping();
    Some(Made {
        from: assigned.right.span(),
        symbols: id
            .and_then(|name| scoping.find_binding(scope, name))
            .into_iter()
            .collect(),
        path: id.is_none().then_some(target),
    })
}

fn within<T>(list: &[(u32, T)], span: Span) -> impl Iterator<Item = &(u32, T)> {
    let from = list.partition_point(|found| found.0 < span.start);
    list[from..].iter().take_while(move |found| found.0 < span.end)
}

impl<'a> Taint<'a> {
    pub fn of(world: &mut World<'_, 'a>, (module, body): (usize, Span), handles: &[SymbolId]) -> Taint<'a> {
        let nodes = relevant(world, module);
        let current = world.module(module);
        let mut taint = Taint {
            symbols: handles.iter().copied().collect(),
            paths: HashSet::new(),
            references: Vec::new(),
            members: Vec::new(),
        };
        let mut made = Vec::new();
        let from = nodes.partition_point(|node| node.0 < body.start);
        let inside = nodes[from..].iter().take_while(|node| node.0 < body.end);
        for &(_, scope, kind) in inside.filter(|node| body.contains_inclusive(node.2.span())) {
            made.extend(taint.note(&current, scope, kind));
        }
        taint.spread(&made);
        taint
    }

    fn note(&mut self, current: &Module<'a>, scope: ScopeId, kind: AstKind<'a>) -> Option<Made<'a>> {
        match kind {
            AstKind::IdentifierReference(id) => {
                let scoping = current.semantic.scoping();
                let found = id.reference_id.get();
                let symbol = found.and_then(|found| scoping.get_reference(found).symbol_id());
                self.references.extend(symbol.map(|symbol| (id.span.start, symbol)));
                None
            }
            AstKind::StaticMemberExpression(member) => {
                let span = member.span;
                let written = current.text.get(span.start as usize..span.end as usize);
                self.members.extend(written.map(|written| (span.start, written)));
                None
            }
            AstKind::VariableDeclarator(declarator) => declaration(declarator),
            AstKind::AssignmentExpression(assigned) => assignment(current, scope, assigned),
            _ => None,
        }
    }

    fn users(&self, made: &[Made<'a>]) -> Users<'a> {
        let mut users = Users::default();
        for (index, one) in made.iter().enumerate() {
            for &(_, symbol) in within(&self.references, one.from) {
                users.by_symbol.entry(symbol).or_default().push(index);
            }
            for &(_, path) in within(&self.members, one.from) {
                users.by_path.entry(path).or_default().push(index);
            }
        }
        users
    }

    fn spread(&mut self, made: &[Made<'a>]) {
        let users = self.users(made);
        let seeds = self.symbols.iter().filter_map(|symbol| users.by_symbol.get(symbol));
        let mut open: Vec<usize> = seeds.flatten().copied().collect();
        let mut done = vec![false; made.len()];
        while let Some(index) = open.pop() {
            if !std::mem::replace(&mut done[index], true) {
                self.reach(&made[index], &users, &mut open);
            }
        }
    }

    fn reach(&mut self, one: &Made<'a>, users: &Users<'a>, open: &mut Vec<usize>) {
        for &symbol in &one.symbols {
            if self.symbols.insert(symbol) {
                open.extend(users.by_symbol.get(&symbol).into_iter().flatten());
            }
        }
        if let Some(path) = one.path.filter(|path| self.paths.insert(path)) {
            open.extend(users.by_path.get(path).into_iter().flatten());
        }
    }

    pub fn parameter_of(&mut self, function: Callable) {
        self.symbols
            .extend(first_binding(function).and_then(|id| id.symbol_id.get()));
    }

    pub fn refers(&self, span: Span) -> bool {
        within(&self.references, span).any(|found| self.symbols.contains(&found.1))
            || (!self.paths.is_empty() && within(&self.members, span).any(|found| self.paths.contains(found.1)))
    }
}

fn relevant<'a>(world: &mut World<'_, 'a>, module: usize) -> Indexed<'a> {
    let current = world.module(module);
    let found = world.nodes.entry(module).or_insert_with(|| {
        let nodes = current.semantic.nodes().iter();
        let mut found: Vec<_> = nodes
            .filter(|node| {
                matches!(
                    node.kind(),
                    AstKind::IdentifierReference(_)
                        | AstKind::StaticMemberExpression(_)
                        | AstKind::VariableDeclarator(_)
                        | AstKind::AssignmentExpression(_)
                )
            })
            .map(|node| (node.kind().span().start, node.scope_id(), node.kind()))
            .collect();
        found.sort_by_key(|node| node.0);
        Rc::new(found)
    });
    found.clone()
}
