use super::Block;
use super::members::{Kind, Member, members, unit_name, units};
use super::tokens::{self, Marks, Names};
use crate::typescript::ParsedFile;
use oxc_ast::ast::{ImportDeclarationSpecifier, Statement};
use oxc_ast_visit::Visit;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::{GetSpan, Span};
use oxc_syntax::symbol::SymbolId;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const MINIMUM_TOKENS: usize = 30;

fn names(file: &ParsedFile, semantic: &Semantic) -> (Names, BTreeSet<u32>) {
    let scoping = semantic.scoping();
    let mut imported = HashMap::new();
    for statement in &file.program.body {
        let Statement::ImportDeclaration(import) = statement else { continue };
        let written = import.source.value.as_str().unwrap_or_default();
        let module = if written.starts_with('.') {
            crate::stated::shapes::module_path(file.path, written).unwrap_or_else(|| written.to_string())
        } else {
            written.to_string()
        };
        for specifier in import.specifiers.iter().flatten() {
            let (local, name) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    (&named.local, named.imported.name().as_str().to_string())
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => (&default.local, "default".into()),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(all) => (&all.local, "*".into()),
            };
            imported.insert(local.span.start, format!("{module}#{name}"));
        }
    }
    let (mut uses, mut modules, mut writes) = (BTreeMap::new(), HashMap::new(), BTreeSet::new());
    for symbol in scoping.symbol_ids() {
        let span = scoping.symbol_span(symbol);
        uses.insert(span.start, symbol);
        if scoping.symbol_scope_id(symbol) == scoping.root_scope_id() {
            let qualified = imported.get(&span.start).cloned();
            let local = || format!("{}#{}", file.path, scoping.symbol_name(symbol));
            modules.insert(symbol, qualified.unwrap_or_else(local));
        }
        for reference in scoping.get_resolved_references(symbol) {
            let start = semantic.nodes().kind(reference.node_id()).span().start;
            uses.insert(start, symbol);
            if reference.is_write() {
                writes.insert(start);
            }
        }
    }
    (Names { uses, modules }, writes)
}

struct Unit<'f, 's, 'a> {
    file: &'f ParsedFile<'a>,
    semantic: &'s Semantic<'a>,
    marks: Marks,
    names: Names,
    writes: BTreeSet<u32>,
}

impl Unit<'_, '_, '_> {
    fn used(&self, span: Span) -> impl Iterator<Item = (u32, SymbolId)> + '_ {
        self.names.uses.range(span.start..span.end).map(|(at, symbol)| (*at, *symbol))
    }

    fn declared(&self, span: Span) -> impl Iterator<Item = SymbolId> + '_ {
        let scoping = self.semantic.scoping();
        self.used(span).filter(move |(at, symbol)| scoping.symbol_span(*symbol).start == *at).map(|(_, symbol)| symbol)
    }

    fn groups(&self, found: &[Member]) -> Vec<Vec<usize>> {
        let owner: HashMap<SymbolId, usize> = found
            .iter()
            .enumerate()
            .flat_map(|(at, member)| self.declared(member.span).map(move |symbol| (symbol, at)))
            .collect();
        let mut root: Vec<usize> = (0..found.len()).collect();
        for (at, member) in found.iter().enumerate() {
            for (_, symbol) in self.used(member.span) {
                let Some(&other) = owner.get(&symbol) else { continue };
                let (from, to) = (root[at], root[other]);
                root.iter_mut().filter(|held| **held == from).for_each(|held| *held = to);
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (at, group) in root.into_iter().enumerate() {
            groups.entry(group).or_default().push(at);
        }
        groups.into_values().collect()
    }

    fn movable(&self, body: Span, group: &[&Member], rest: &[Span]) -> bool {
        let inside = |symbol: SymbolId| {
            let at = self.semantic.scoping().symbol_span(symbol);
            group.iter().any(|member| member.span.start <= at.start && at.end <= member.span.end)
        };
        let mut tainted: BTreeSet<SymbolId> = BTreeSet::new();
        for _ in 0..2 {
            for span in rest {
                if self.used(*span).any(|(_, symbol)| inside(symbol) || tainted.contains(&symbol)) {
                    tainted.extend(self.declared(*span));
                }
            }
        }
        group.iter().all(|member| {
            let marked = self.marks.markup.iter().any(|at| member.span.start <= *at && *at < member.span.end);
            !marked
                && self.used(member.span).all(|(at, symbol)| {
                    let outer = body.start <= self.semantic.scoping().symbol_span(symbol).start && !inside(symbol);
                    !tainted.contains(&symbol) && !(outer && self.writes.contains(&at))
                })
        })
    }

    fn block(&self, unit: &str, group: &[&Member], place: &dyn Fn(u32) -> (usize, usize)) -> Option<Block> {
        let has = |wanted: &[Kind]| group.iter().any(|member| wanted.contains(&member.kind));
        let substantial = group.iter().any(|member| member.substantial);
        if group.len() < 2 || !has(&[Kind::State, Kind::Ref]) || !substantial {
            return None;
        }
        let scoping = self.semantic.scoping();
        let own = |symbol: SymbolId| {
            let at = scoping.symbol_span(symbol);
            group.iter().any(|member| member.span.start <= at.start && at.end <= member.span.end)
        };
        let (mut unordered, mut ordered, mut length) = (Vec::new(), Vec::new(), 0);
        for member in group {
            let pieces = tokens::pieces(self.file, &self.marks, &self.names, &own, member.span);
            length += pieces.len();
            if member.kind == Kind::Effect { ordered.push(pieces) } else { unordered.push(pieces) }
        }
        let names: Vec<String> = group
            .iter()
            .flat_map(|member| {
                let held: Vec<SymbolId> = self.declared(member.span).collect();
                let outer = held.into_iter().filter(|symbol| {
                    !matches!(member.kind, Kind::Effect) && scoping.symbol_span(*symbol).start >= member.span.start
                });
                outer.take(1).map(|symbol| scoping.symbol_name(symbol).to_string()).collect::<Vec<_>>()
            })
            .collect();
        let (line, column) = place(group[0].span.start);
        let key = tokens::canonical(unordered, ordered);
        (length >= MINIMUM_TOKENS).then(|| Block { unit: unit.to_string(), names, key, line, column })
    }
}

fn hooked(source: &str) -> bool {
    let imported = ["'react'", "\"react\"", "'preact/hooks'", "\"preact/hooks\"", "React.use"];
    let stateful = ["useState", "useReducer", "useRef"];
    imported.iter().any(|mark| source.contains(mark)) && stateful.iter().any(|mark| source.contains(mark))
}

pub fn read(path: &str, source: &str, place: &dyn Fn(u32) -> (usize, usize), blocks: &mut Vec<Block>) {
    if !hooked(source) {
        return;
    }
    crate::typescript::with_tokens(path, source, |file| {
        let semantic = SemanticBuilder::new().with_build_nodes(true).build(file.program).semantic;
        let mut marks = Marks::default();
        marks.visit_program(file.program);
        let (names, writes) = names(file, &semantic);
        let unit = Unit { file, semantic: &semantic, marks, names, writes };
        for (name, body) in file.program.body.iter().flat_map(units).filter(|(name, _)| unit_name(name)) {
            let (found, rest) = members(body);
            for group in unit.groups(&found) {
                let group: Vec<&Member> = group.iter().map(|at| &found[*at]).collect();
                if unit.movable(body.span, &group, &rest) {
                    blocks.extend(unit.block(&name, &group, place));
                }
            }
        }
    });
}
