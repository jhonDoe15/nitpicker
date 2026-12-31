use super::super::things::{Callable, World};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

pub struct Taint {
    symbols: HashSet<SymbolId>,
    paths: Vec<String>,
    references: Vec<(u32, SymbolId)>,
    members: Vec<(u32, String)>,
}

struct Made {
    from: Span,
    symbols: Vec<SymbolId>,
    path: Option<String>,
}

fn result_of_a_query(value: &Expression) -> bool {
    matches!(value.get_inner_expression(), Expression::AwaitExpression(_))
}

impl Taint {
    pub fn of(world: &World, module: usize, body: Span, handles: &[SymbolId]) -> Taint {
        let current = world.module(module);
        let scoping = current.semantic.scoping();
        let text = current.text;
        let mut taint = Taint {
            symbols: handles.iter().copied().collect(),
            paths: Vec::new(),
            references: Vec::new(),
            members: Vec::new(),
        };
        let mut made = Vec::new();
        for node in current.semantic.nodes().iter() {
            let kind = node.kind();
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
                    let written = text[span.start as usize..span.end as usize].to_string();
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
                        .and_then(|name| scoping.find_binding(node.scope_id(), name))
                        .into_iter()
                        .collect();
                    let path = id.is_none().then(|| target.to_string());
                    made.push(Made {
                        from: assigned.right.span(),
                        symbols,
                        path,
                    });
                }
                _ => {}
            }
        }
        taint.references.sort_by_key(|found| found.0);
        taint.members.sort_by_key(|found| found.0);
        taint.spread(&made);
        taint
    }

    fn spread(&mut self, made: &[Made]) {
        let mut open: Vec<&Made> = made.iter().collect();
        loop {
            let before = open.len();
            open.retain(|made| {
                if !self.refers(made.from) {
                    return true;
                }
                self.symbols.extend(made.symbols.iter().copied());
                self.paths.extend(made.path.clone());
                false
            });
            if open.len() == before {
                break;
            }
        }
    }

    pub fn parameter_of(&mut self, function: Callable) {
        let parameters = match function {
            Callable::Function(function) => &function.params,
            Callable::Arrow(arrow) => &arrow.params,
        };
        let first = parameters
            .items
            .first()
            .and_then(|parameter| parameter.pattern.get_binding_identifier());
        self.symbols.extend(first.and_then(|id| id.symbol_id.get()));
    }

    pub fn refers(&self, span: Span) -> bool {
        let from = self.references.partition_point(|found| found.0 < span.start);
        let inside = self.references[from..].iter().take_while(|found| found.0 < span.end);
        if inside.into_iter().any(|found| self.symbols.contains(&found.1)) {
            return true;
        }
        let from = self.members.partition_point(|found| found.0 < span.start);
        let mut members = self.members[from..].iter().take_while(|found| found.0 < span.end);
        !self.paths.is_empty() && members.any(|found| self.paths.contains(&found.1))
    }
}
