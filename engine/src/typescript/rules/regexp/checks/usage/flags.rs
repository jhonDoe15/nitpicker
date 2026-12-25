//! no-useless-flag, as the preset runs it (`ignore: ["i", "m", "s"]`): a `g` or `y` flag that no use of the regular
//! expression reads, found by following the expression to the calls that use it in the order ESLint walks the file,
//! and the flags of a literal whose source alone a `RegExp` call reads.
use super::super::super::Found;
use super::super::super::ast::Pattern;
use super::super::super::usage::types::Tracker;
use super::super::super::usage::{Ref, references};
use super::{Span, USELESS_FLAG, flag_span, flags_span, known_method, regex_flags};
use crate::typescript::rules::support::code_path::{Listener, walk};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const OWNED: &str = "The flags of this RegExp literal are useless because only the source of the regex is used.";
const LOOPS: [&str; 5] = [
    "WhileStatement",
    "DoWhileStatement",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
];
const METHODS: [(&str, usize); 8] = [
    ("search", 1),
    ("split", 1),
    ("test", 1),
    ("exec", 1),
    ("match", 1),
    ("matchAll", 1),
    ("replace", 2),
    ("replaceAll", 2),
];

/// Where a node is met: its code path and the innermost loop or loop statement around it there.
type Place = (u32, Option<u32>);

#[derive(Default)]
struct Read {
    marked: bool,
    /// Where `exec` or `test` read it.
    run_at: Option<Place>,
}

/// `RegExpReference`: one regular expression with the flag, and the uses of it the walk has seen.
struct Reference {
    regexp: usize,
    define: Option<Place>,
    reads: Vec<(u32, Read)>,
    used: Vec<(&'static str, Vec<u32>)>,
    track: bool,
}

impl Reference {
    fn used_in(&self, kinds: &[&str]) -> bool {
        self.used.iter().any(|(kind, _)| kinds.contains(kind))
    }

    fn mark(&mut self, kind: &'static str, node: u32, run_at: Option<Place>) {
        if let Some((_, read)) = self.reads.iter_mut().find(|(at, _)| *at == node) {
            read.marked = true;
            read.run_at = run_at.or(read.run_at);
        }
        self.add_used(kind, node);
    }

    fn add_used(&mut self, kind: &'static str, node: u32) {
        match self.used.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, nodes)) => nodes.push(node),
            None => self.used.push((kind, vec![node])),
        }
    }
}

struct Flag {
    flag: char,
    short_circuit: &'static [&'static str],
    list: Vec<Reference>,
    map: HashMap<u32, usize>,
}

struct Walker<'r, 't, 's, 'a, 'v> {
    scopes: &'s Scopes<'a, 'v>,
    tracker: &'r Tracker<'t, 'a, 'v>,
    found: &'r [Found<'v>],
    /// The `RegExp` calls the flag rules see, met at the program's start, and the literals, met where written.
    calls: Vec<usize>,
    literals: HashMap<u32, usize>,
    stack: Vec<(u32, Vec<u32>)>,
    flags: [Flag; 2],
}

impl<'v> Walker<'_, '_, '_, '_, 'v> {
    fn place(&self) -> Option<Place> {
        self.stack.last().map(|(path, loops)| (*path, loops.last().copied()))
    }

    fn register(&mut self, index: usize) {
        let regexp = &self.found[index];
        let flags = regexp.flags.clone().unwrap_or_default();
        let found = references(self.scopes, regexp.node);
        for state in &mut self.flags {
            if !flags.contains(state.flag) {
                continue;
            }
            let at = state.list.len();
            let mut reference = Reference {
                regexp: index,
                define: None,
                reads: Vec::new(),
                used: Vec::new(),
                track: true,
            };
            state.map.insert(regexp.node.index, at);
            for found in &found {
                match found {
                    Ref::Argument(node, _) | Ref::Member(node, _) => {
                        state.map.insert(node.index, at);
                        if !reference.reads.iter().any(|(known, _)| *known == node.index) {
                            reference.reads.push((node.index, Read::default()));
                        }
                    }
                    _ => reference.track = false,
                }
            }
            state.list.push(reference);
        }
    }

    fn method_call(&mut self, call: Node<'v>) {
        let Some((object, name)) = known_method(call, &METHODS) else {
            return;
        };
        let first = call.nodes("arguments").first().copied();
        let place = self.place();
        let tracker = self.tracker;
        for state in &mut self.flags {
            let short_circuit = state.short_circuit;
            let target = if matches!(name.as_str(), "test" | "exec") {
                Some(object)
            } else {
                first
            };
            let Some(target) = target else { continue };
            let Some(&at) = state.map.get(&target.index) else {
                continue;
            };
            let reference = &mut state.list[at];
            match name.as_str() {
                "search" | "split" => {
                    if reference.used_in(short_circuit) {
                        continue;
                    }
                    if !tracker.is_string(object) {
                        reference.track = false;
                        continue;
                    }
                    reference.mark(if name == "search" { "search" } else { "split" }, target.index, None);
                }
                "test" | "exec" => {
                    if !reference.used_in(short_circuit) {
                        reference.mark(if name == "test" { "test" } else { "exec" }, target.index, place);
                    }
                }
                "match" => reference.add_used("match", target.index),
                "matchAll" => reference.add_used("matchAll", target.index),
                "replace" => reference.add_used("replace", target.index),
                _ => reference.add_used("replaceAll", target.index),
            }
        }
    }
}

fn is_loop_part(node: Node) -> bool {
    let statement = node.kind().ends_with("Statement") || node.kind().ends_with("Declaration");
    LOOPS.contains(&node.kind()) || (statement && node.parent().is_some_and(|parent| LOOPS.contains(&parent.kind())))
}

impl<'v> Listener<'v> for Walker<'_, '_, '_, '_, 'v> {
    fn code_path_start(&mut self, node: Node<'v>) {
        self.stack.push((node.index, Vec::new()));
    }

    fn code_path_end(&mut self, _node: Node<'v>) {
        self.stack.pop();
    }

    fn enter(&mut self, node: Node<'v>) {
        if is_loop_part(node)
            && let Some((_, loops)) = self.stack.last_mut()
        {
            loops.push(node.index);
        }
        if node.is("Program") {
            for index in std::mem::take(&mut self.calls) {
                self.register(index);
            }
        } else if let Some(index) = self.literals.get(&node.index).copied() {
            self.register(index);
        }
    }

    fn leave(&mut self, node: Node<'v>) {
        if matches!(node.kind(), "Literal" | "NewExpression" | "CallExpression") {
            let place = self.place();
            for state in &mut self.flags {
                if let Some(&at) = state.map.get(&node.index)
                    && self.found[state.list[at].regexp].node == node
                {
                    state.list[at].define = place;
                }
            }
        }
        if node.is("CallExpression") {
            self.method_call(node);
        }
        if is_loop_part(node)
            && let Some((_, loops)) = self.stack.last_mut()
        {
            loops.pop();
        }
    }
}

/// `getReportData` of the `g` rule: every read marked, at most one `exec` or `test` where the expression is written.
fn global_message(reference: &Reference) -> Option<&'static str> {
    let mut runs = 0;
    for (_, read) in &reference.reads {
        if !read.marked {
            return None;
        }
        if let Some(run_at) = read.run_at {
            if reference.define != Some(run_at) {
                return None;
            }
            runs += 1;
            if runs > 1 {
                return None;
            }
        }
    }
    Some(match reference.used.as_slice() {
        [("split", _)] => "The 'g' flag is unnecessary because 'String.prototype.split' ignores the 'g' flag.",
        [("search", _)] => "The 'g' flag is unnecessary because 'String.prototype.search' ignores the 'g' flag.",
        [("exec", nodes)] if nodes.len() == 1 => {
            "The 'g' flag is unnecessary because the regex is used only once in 'RegExp.prototype.exec'."
        }
        [("test", nodes)] if nodes.len() == 1 => {
            "The 'g' flag is unnecessary because the regex is used only once in 'RegExp.prototype.test'."
        }
        _ => "The 'g' flag is unnecessary because the regex does not use global search.",
    })
}

pub fn check<'v>(
    text: &str,
    scopes: &Scopes<'_, 'v>,
    tracker: &Tracker<'_, '_, 'v>,
    program: Node<'v>,
    found: &[Found<'v>],
    parsed: &[Option<Pattern>],
    reports: &mut Vec<(&'static str, Span, String)>,
) {
    owned(found, parsed, reports);
    let valid: Vec<usize> = (0..found.len())
        .filter(|index| {
            parsed[*index].is_some()
                && found[*index]
                    .flags
                    .as_deref()
                    .is_some_and(|flags| flags.contains(['g', 'y']))
        })
        .collect();
    if valid.is_empty() {
        return;
    }
    let (literals, calls): (Vec<usize>, Vec<usize>) =
        valid.into_iter().partition(|index| found[*index].node.is("Literal"));
    let literals = literals
        .into_iter()
        .map(|index| (found[index].node.index, index))
        .collect();
    let flags = [
        Flag {
            flag: 'g',
            short_circuit: &["match", "matchAll", "replace", "replaceAll"],
            list: Vec::new(),
            map: HashMap::new(),
        },
        Flag {
            flag: 'y',
            short_circuit: &["search", "exec", "test", "match", "matchAll", "replace", "replaceAll"],
            list: Vec::new(),
            map: HashMap::new(),
        },
    ];
    let mut walker = Walker {
        scopes,
        tracker,
        found,
        calls,
        literals,
        stack: Vec::new(),
        flags,
    };
    walk(program, &mut walker);
    for state in &walker.flags {
        for reference in &state.list {
            if reference.reads.is_empty() || !reference.track || reference.used_in(state.short_circuit) {
                continue;
            }
            let message = if state.flag == 'g' {
                global_message(reference)
            } else {
                reference
                    .reads
                    .iter()
                    .all(|(_, read)| read.marked)
                    .then_some("The 'y' flag is unnecessary because 'String.prototype.split' ignores the 'y' flag.")
            };
            if let Some(message) = message {
                let regexp = &found[reference.regexp];
                reports.push((
                    USELESS_FLAG,
                    flag_span(text, regexp.node, regexp.flags_node, state.flag),
                    message.to_string(),
                ));
            }
        }
    }
}

/// `createOwnedRegExpFlagsVisitor`: a literal whose flags a `RegExp` call drops, reading only its source.
fn owned(found: &[Found], parsed: &[Option<Pattern>], reports: &mut Vec<(&'static str, Span, String)>) {
    for (regexp, pattern) in found.iter().zip(parsed) {
        let (Some(_), Some(source)) = (pattern, &regexp.source) else {
            continue;
        };
        if regexp.node.is("Literal") {
            continue;
        }
        let literals = match &source.regexp {
            None => source.owned_literals(),
            Some((_, owner)) if regexp.node.nodes("arguments").len() >= 2 => owner.iter().copied().collect(),
            Some(_) => Vec::new(),
        };
        for literal in literals {
            let Some(flags) = regex_flags(literal) else { continue };
            if flags.chars().any(|flag| flag != 'u') {
                reports.push((USELESS_FLAG, flags_span(literal, Some(literal)), OWNED.to_string()));
            }
        }
    }
}
