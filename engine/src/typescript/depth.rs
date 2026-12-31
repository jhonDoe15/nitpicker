//! Finds the files nested too deep to walk. The parser recurses once per bracket and once per link of a
//! right-nested chain (`a ? b : c ? ...`, `a => b => ...`, `a = b = ...`, `else if`), so a text that may nest past
//! `NESTING_LIMIT` that way is first parsed on its own thread with a stack sized for it; chains the parser builds in a
//! loop (`a + b + ...`, `x.f().g()...`) are measured on the tree.
use crate::engine::guard::{NESTING_LIMIT, TooDeep};
use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use oxc_parser::{ParseOptions, Parser};
use oxc_span::SourceType;

/// More than the most tree levels that one byte of source can open; `[` or `{` opens one or two.
const LEVELS_PER_BYTE: usize = 4;

/// Stack per possible level of the probe parse; the parser takes well under this per level. Debug builds keep every
/// local of the parser's frames, so they take several times more.
const STACK_PER_LEVEL: usize = if cfg!(debug_assertions) { 16 << 10 } else { 1 << 10 };

/// The largest stack the probe asks for: about four million levels. Only address space is reserved; the pages the
/// parse never reaches are never touched.
const MOST_STACK: usize = (4 * STACK_PER_LEVEL) << 20;

/// Whether the file nests deeper than `NESTING_LIMIT`, decided without letting the parser overflow the caller's
/// stack: a text whose brackets and chain links could reach the limit is parsed on a thread whose stack fits every
/// one of them, and its tree is measured there. A file the probe cannot read safely counts as too deep.
pub fn text_too_deep(text: &str, source_type: SourceType, options: ParseOptions) -> bool {
    if level_starts(text) <= NESTING_LIMIT {
        return false;
    }
    let levels = possible_levels(text);
    if levels <= NESTING_LIMIT {
        return false;
    }
    let stack = (levels * STACK_PER_LEVEL).clamp(crate::engine::guard::STACK, MOST_STACK);
    let probe = move || {
        let allocator = Allocator::default();
        tree_too_deep(
            &Parser::new(&allocator, text, source_type)
                .with_options(options)
                .parse()
                .program,
        )
    };
    std::thread::scope(
        |scope| match std::thread::Builder::new().stack_size(stack).spawn_scoped(scope, probe) {
            Ok(probe) => probe.join().unwrap_or(true),
            Err(_) => true,
        },
    )
}

/// Whether the tree nests deeper than `NESTING_LIMIT`; the walk stops at the limit, so it cannot overflow.
pub fn tree_too_deep(program: &Program) -> bool {
    if program.source_text.len() * LEVELS_PER_BYTE <= NESTING_LIMIT {
        return false;
    }
    crate::engine::guard::stopped_too_deep(|| Depth { now: 0 }.visit_program(program))
}

/// Counts the nodes open on the way down to the current one.
struct Depth {
    now: usize,
}

impl<'a> Visit<'a> for Depth {
    fn enter_node(&mut self, _: AstKind<'a>) {
        self.now += 1;
        if self.now > NESTING_LIMIT {
            std::panic::panic_any(TooDeep);
        }
    }

    fn leave_node(&mut self, _: AstKind<'a>) {
        self.now -= 1;
    }
}

/// At least `possible_levels`, and cheap: every byte that may start a level, wherever it stands.
fn level_starts(text: &str) -> usize {
    if text.len() <= NESTING_LIMIT {
        return text.len();
    }
    let starts = |byte: &&u8| matches!(byte, b'`' | b'(' | b'[' | b'{' | b'?' | b'=');
    text.as_bytes().iter().filter(starts).count() + memchr::memmem::find_iter(text.as_bytes(), "else").count()
}

/// An upper bound, for real code, of how deep the parser can recurse: the deepest bracket nesting plus every link
/// that can start a right-nested chain (`?` of a conditional, `=>`, a lone `=`, `else`). Strings and comments are
/// skipped; regular expressions and JSX text are not, which can only make the bound larger.
fn possible_levels(text: &str) -> usize {
    let bytes = text.as_bytes();
    let (mut open, mut deepest, mut links) = (Vec::new(), 0usize, 0usize);
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        let next = bytes.get(at + 1).copied();
        if open.last() == Some(&b'`') {
            match byte {
                b'\\' => at += 1,
                b'`' => drop(open.pop()),
                b'$' if next == Some(b'{') => {
                    open.push(b'$');
                    at += 1;
                }
                _ => {}
            }
        } else {
            match byte {
                b'/' if next == Some(b'/') => at = end_of(bytes, at, b"\n"),
                b'/' if next == Some(b'*') => at = end_of(bytes, at + 2, b"*/"),
                b'\'' | b'"' => at = string_end(bytes, at),
                b'`' | b'(' | b'[' | b'{' => open.push(byte),
                b')' | b']' | b'}' => drop(open.pop()),
                b'?' if !matches!(next, Some(b'.' | b'?')) => links += 1,
                b'=' if is_link(bytes, at) => links += 1,
                b'e' if bytes[at..].starts_with(b"else") => links += 1,
                _ => {}
            }
        }
        deepest = deepest.max(open.len());
        at += 1;
    }
    deepest + links
}

/// An `=` that assigns or starts an arrow body: not part of `==`, `!=`, `<=`, `>=` or another operator.
fn is_link(bytes: &[u8], at: usize) -> bool {
    let before = at.checked_sub(1).map(|before| bytes[before]);
    let after = bytes.get(at + 1).copied();
    !matches!(before, Some(b'=' | b'!' | b'<' | b'>')) && after != Some(b'=')
}

/// The index of the last byte of `close` after `from`, or the end of the text.
fn end_of(bytes: &[u8], from: usize, close: &[u8]) -> usize {
    let found = bytes[from..].windows(close.len()).position(|window| window == close);
    found.map_or(bytes.len(), |found| from + found + close.len() - 1)
}

/// The index of the quote that closes the string opened at `from`, or of the line break that ends it unclosed.
fn string_end(bytes: &[u8], from: usize) -> usize {
    let quote = bytes[from];
    let mut at = from + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1,
            b'\n' => return at,
            byte if byte == quote => return at,
            _ => {}
        }
        at += 1;
    }
    bytes.len()
}
