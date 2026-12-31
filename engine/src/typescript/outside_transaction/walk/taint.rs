use super::super::things::{Callable, World};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression};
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

fn result_of_a_query(value: &Expression) -> bool {
    matches!(value.get_inner_expression(), Expression::AwaitExpression(_))
}

impl<'a> Taint<'a> {
    pub fn of(world: &mut World<'_, 'a>, module: usize, body: Span, handles: &[SymbolId]) -> Taint<'a> {
        let nodes = relevant(world, module);
        let current = world.module(module);
        let scoping = current.semantic.scoping();
        let text = current.text;
        let mut taint = Taint {
            symbols: handles.iter().copied().collect(),
            paths: HashSet::new(),
            references: Vec::new(),
            members: Vec::new(),
        };
        let mut made = Vec::new();
        let from = nodes.partition_point(|node| node.0 < body.start);
        for &(_, scope, kind) in nodes[from..].iter().take_while(|node| node.0 < body.end) {
            if !body.contains_inclusive(kind.span()) {
                continue;
            }
            match kind {
                AstKind::IdentifierReference(id) => {
                    let symbol = id
                        .reference_id
                        .get()
                        .and_then(|found| scoping.get_reference(found).symbol_id());
                    taint.references.extend(symbol.map(|symbol| (id.span.start, symbol)));
                }
                AstKind::StaticMemberExpression(member) => {
                    let span = member.span;
                    let written = &text[span.start as usize..span.end as usize];
                    taint.members.push((span.start, written));
                }
                AstKind::VariableDeclarator(declarator) => {
                    if let Some(init) = declarator.init.as_ref().filter(|init| !result_of_a_query(init)) {
                        let symbols = declarator.id.get_binding_identifiers();
                        let symbols = symbols.iter().filter_map(|id| id.symbol_id.get()).collect();
                        made.push(Made {
                            from: init.span(),
                            symbols,
                            path: None,
                        });
                    }
                }
                AstKind::AssignmentExpression(assigned) if !result_of_a_query(&assigned.right) => {
                    let span = assigned.left.span();
                    let target = &text[span.start as usize..span.end as usize];
                    let id = match &assigned.left {
                        AssignmentTarget::AssignmentTargetIdentifier(id) => Some(id.name),
                        _ => None,
                    };
                    let symbols = id
                        .and_then(|name| scoping.find_binding(scope, name))
                        .into_iter()
                        .collect();
                    made.push(Made {
                        from: assigned.right.span(),
                        symbols,
                        path: id.is_none().then_some(target),
                    });
                }
                _ => {}
            }
        }
        taint.spread(&made);
        taint
    }

    fn within<T>(list: &[(u32, T)], span: Span) -> impl Iterator<Item = &(u32, T)> {
        let from = list.partition_point(|found| found.0 < span.start);
        list[from..].iter().take_while(move |found| found.0 < span.end)
    }

    fn spread(&mut self, made: &[Made<'a>]) {
        let mut by_symbol: HashMap<SymbolId, Vec<usize>> = HashMap::new();
        let mut by_path: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, one) in made.iter().enumerate() {
            for &(_, symbol) in Self::within(&self.references, one.from) {
                by_symbol.entry(symbol).or_default().push(index);
            }
            for &(_, path) in Self::within(&self.members, one.from) {
                by_path.entry(path).or_default().push(index);
            }
        }
        let mut open: Vec<usize> = self
            .symbols
            .iter()
            .filter_map(|symbol| by_symbol.get(symbol))
            .flatten()
            .copied()
            .collect();
        let mut done = vec![false; made.len()];
        while let Some(index) = open.pop() {
            if std::mem::replace(&mut done[index], true) {
                continue;
            }
            for &symbol in &made[index].symbols {
                if self.symbols.insert(symbol) {
                    open.extend(by_symbol.get(&symbol).into_iter().flatten());
                }
            }
            if let Some(path) = made[index].path.filter(|path| self.paths.insert(path)) {
                open.extend(by_path.get(path).into_iter().flatten());
            }
        }
    }

    pub fn parameter_of(&mut self, function: Callable) {
        self.symbols
            .extend(function.first_binding().and_then(|id| id.symbol_id.get()));
    }

    pub fn refers(&self, span: Span) -> bool {
        Self::within(&self.references, span).any(|found| self.symbols.contains(&found.1))
            || (!self.paths.is_empty() && Self::within(&self.members, span).any(|found| self.paths.contains(found.1)))
    }
}

fn relevant<'a>(world: &mut World<'_, 'a>, module: usize) -> Rc<Vec<(u32, ScopeId, AstKind<'a>)>> {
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
