//! Reads whose failure becomes an empty value.
use super::follow::Site;
use super::links::{Key, Scope};
use crate::typescript::ParsedFile;
use crate::typescript::failures::calls::view::{argument, method};
use crate::typescript::failures::calls::{Act, Called, started};
use crate::typescript::failures::signs::empty::{Dropped, Empty, Ending, ending, handler};
use crate::typescript::failures::signs::logs::Told;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, CallExpression, Expression, TryStatement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;

/// A read that hides its failure behind an empty value.
#[derive(Clone)]
pub struct Drop {
    pub file: String,
    pub place: (usize, usize),
    pub empty: Empty,
    pub told: Option<Told>,
    pub read: Called,
    /// The call of the helper that hands the value on, for its callers.
    pub helper: Option<Called>,
}

/// A place in a function where such a value comes in.
pub struct Entry {
    pub function: NodeId,
    pub site: Site,
    pub drop: Drop,
}

/// The empty values that the helpers of the project hand to their callers.
pub type Handed = HashMap<Key, Vec<Drop>>;

const FILES: &[&str] = &[
    "fs",
    "node:fs",
    "fs/promises",
    "node:fs/promises",
    "fs-extra",
    "graceful-fs",
];
const IN_A_FILE: &[&str] = &["file", "dir", "directory", "folder", "path"];
const FILE_CALLS: &[&str] = &[
    "readFile",
    "readdir",
    "readJson",
    "readJSON",
    "readFileSync",
    "existsSync",
    "File(",
    "filePath",
    "Deno.read",
    "Bun.file",
];
/// Calls that run a program, which refuses to make a second thing under its name.
const RUNNING: &[&str] = &["exec", "execa", "spawn", "shell", "sh"];
const BODIES: &[&str] = &["request", "req", "res", "response", "fs", "fsp", "Deno", "Bun"];

pub struct Reader<'r, 'b> {
    pub scope: Scope<'r, 'b>,
    pub parsed: &'r ParsedFile<'b>,
    pub relative: &'r str,
}

impl<'b> Reader<'_, 'b> {
    fn is_file(&self, call: &'b CallExpression<'b>, called: &Called) -> bool {
        let imports = self.scope.files.outline(self.scope.file);
        let source = imports.as_ref().and_then(|file| file.links.imports.get(called.root()));
        let is_library = source.is_some_and(|import| FILES.contains(&import.source.as_str()));
        let is_said = words(&called.name)
            .iter()
            .any(|word| IN_A_FILE.contains(&word.as_str()));
        is_library
            || is_said
            || self
                .scope
                .target(&call.callee)
                .and_then(|key| self.scope.files.text(&key))
                .is_some_and(|(text, _)| FILE_CALLS.iter().any(|name| text.contains(name)))
    }

    /// The name of the function says that it reads.
    fn is_in_reader(&self, function: NodeId) -> bool {
        let nodes = self.scope.nodes.semantic.nodes();
        let name = match nodes.kind(function) {
            AstKind::Function(function) => function.id.as_ref().map(|name| name.name.to_string()),
            _ => None,
        };
        let name = name.or_else(|| match self.scope.nodes.above(function).1 {
            AstKind::VariableDeclarator(variable) => variable.id.get_identifier_name().map(|name| name.to_string()),
            AstKind::MethodDefinition(method) => method.key.name().and_then(|name| name.as_str().map(str::to_string)),
            AstKind::PropertyDefinition(field) => field.key.name().and_then(|name| name.as_str().map(str::to_string)),
            AstKind::ObjectProperty(member) => member.key.name().and_then(|name| name.as_str().map(str::to_string)),
            _ => None,
        });
        name.is_some_and(|name| Act::of_name(&name) == Some(Act::Read))
    }

    fn read(&self, call: &'b CallExpression<'b>, function: NodeId) -> Option<Called> {
        let called = Called::of(call, self.scope.nodes.text(call.span));
        let is_read = match called.act {
            Some(act) => act == Act::Read,
            None => self.is_in_reader(function) && !called.is_of_language() && !called.name.is_empty(),
        };
        let runs_program = called.act.is_none() && RUNNING.contains(&called.first_word().as_str());
        let is_other = called.is_of_files()
            || runs_program
            || called.is_cache()
            || called.is_in_browser()
            || BODIES.contains(&called.root());
        (is_read && !is_other && !self.is_file(call, &called)).then_some(called)
    }

    fn drop(&self, dropped: Dropped, read: Called) -> Drop {
        let lines = &self.parsed.lines;
        let column = lines.column_utf16(self.parsed.text, dropped.start) as usize + 1;
        let place = (lines.line(dropped.start) as usize, column);
        let Dropped { empty, told, .. } = dropped;
        Drop {
            file: self.relative.to_string(),
            place,
            empty,
            told,
            read,
            helper: None,
        }
    }

    fn of_call(&self, call: &'b CallExpression<'b>) -> Option<Entry> {
        let (object, name) = method(call)?;
        let given = match (name, call.arguments.len()) {
            ("catch", 1) => argument(call, 0)?,
            ("then", 2) => argument(call, 1)?,
            _ => return None,
        };
        let dropped = handler(given).filter(|_| !self.has_stop(given.span()))?;
        let function = self.scope.nodes.function(call.node_id.get())?;
        let read = self.read(started(object)?, function)?;
        let site = Site::Call(call.span, dropped.empty.clone());
        Some(Entry {
            function,
            site,
            drop: self.drop(dropped, read),
        })
    }

    /// The handler calls something that throws in its turn.
    fn has_stop(&self, region: Span) -> bool {
        let mut kinds = self.scope.nodes.within(region);
        kinds.any(|(_, kind)| matches!(kind, AstKind::CallExpression(call) if self.scope.stops(call)))
    }

    /// One entry for each read in the block that can fail, the last one first.
    fn of_clause(&self, tried: &'b TryStatement<'b>) -> Option<Vec<Entry>> {
        let clause = tried.handler.as_ref().filter(|clause| !self.has_stop(clause.span))?;
        let function = self.scope.nodes.function(tried.node_id.get())?;
        let dropped = match ending(&clause.body.body)? {
            Ending::Returns(dropped) | Ending::Sets(dropped) => dropped,
            Ending::Leaves { told } => Dropped {
                start: clause.span.start,
                empty: Empty::Undefined,
                told,
            },
        };
        let nodes = self.scope.nodes;
        let awaited = nodes
            .within(tried.block.span)
            .filter(|(id, _)| nodes.function(*id) == Some(function));
        let mut calls: Vec<(Span, Called)> = awaited
            .filter_map(|(_, kind)| match kind {
                AstKind::AwaitExpression(waited) => {
                    Some((waited.span, self.read(started(&waited.argument)?, function)?))
                }
                _ => None,
            })
            .collect();
        if calls.is_empty() || self.is_told_by_null(tried, function, &dropped.empty) {
            return None;
        }
        let says_so = |(_, called): &(Span, Called)| called.act == Some(Act::Read);
        if calls.iter().any(says_so) {
            calls.retain(says_so);
        } else {
            calls.drain(..calls.len() - 1);
        }
        let entry = |(read, called)| Entry {
            function,
            site: Site::Clause {
                tried: tried.span,
                read,
            },
            drop: self.drop(dropped.clone(), called),
        };
        Some(calls.into_iter().rev().map(entry).collect())
    }

    /// The block fills a variable with a `Map` or `Set`, which is never null, and the code asks whether it is null.
    fn is_told_by_null(&self, tried: &'b TryStatement<'b>, function: NodeId, empty: &Empty) -> bool {
        let nodes = self.scope.nodes;
        let own = nodes.semantic.nodes().kind(function).span();
        let filled = nodes.within(tried.block.span).filter_map(|(_, kind)| match kind {
            AstKind::AssignmentExpression(set) => match (&set.left, set.right.get_inner_expression()) {
                (AssignmentTarget::AssignmentTargetIdentifier(name), Expression::NewExpression(_)) => {
                    nodes.symbol(name)
                }
                _ => None,
            },
            _ => None,
        });
        let filled: Vec<SymbolId> = filled
            .filter(|_| matches!(empty, Empty::Null | Empty::Undefined))
            .collect();
        let asks = |used: NodeId| match nodes.above(used).1 {
            AstKind::UnaryExpression(unary) => unary.operator.is_not(),
            AstKind::BinaryExpression(compared) => compared.operator.is_equality(),
            AstKind::IfStatement(_) => true,
            _ => false,
        };
        !filled.is_empty()
            && filled.into_iter().any(|name| {
                let mut uses = nodes
                    .uses(name)
                    .filter(|used| own.contains_inclusive(nodes.semantic.nodes().kind(*used).span()));
                uses.any(asks)
            })
    }

    /// The reads of the file that hide their failure.
    pub fn own(&self) -> Vec<Entry> {
        let whole = self.parsed.program.span;
        let kinds = self.scope.nodes.within(whole);
        kinds
            .flat_map(|(_, kind)| match kind {
                AstKind::CallExpression(call) => self.of_call(call).into_iter().collect(),
                AstKind::TryStatement(tried) => self.of_clause(tried).unwrap_or_default(),
                _ => Vec::new(),
            })
            .collect()
    }

    /// The calls of helpers that hide a failure.
    pub fn handed(&self, handed: &Handed) -> Vec<Entry> {
        let mut found = Vec::new();
        for (id, kind) in self.scope.nodes.within(self.parsed.program.span) {
            let AstKind::CallExpression(call) = kind else { continue };
            let Some(function) = self.scope.nodes.function(id) else {
                continue;
            };
            let Some(drops) = self.scope.target(&call.callee).and_then(|key| handed.get(&key)) else {
                continue;
            };
            for drop in drops {
                let helper = Some(Called::of(call, self.scope.nodes.text(call.span)));
                let site = Site::Call(call.span, drop.empty.clone());
                found.push(Entry {
                    function,
                    site,
                    drop: Drop { helper, ..drop.clone() },
                });
            }
        }
        found
    }
}
