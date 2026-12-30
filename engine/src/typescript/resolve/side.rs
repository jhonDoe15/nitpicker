//! Reading a file that a rule reads on the side, such as an imported helper. The compiler's parser recovers from
//! syntax errors; the engine's parser does not recover the same way, so a side file that does not parse cleanly is not
//! read, and what it exports is unknown to the rule. Its own row says that it was not checked. A JavaScript file is
//! read as TSX when only that parses, as the compiler parses TypeScript syntax in JavaScript files.
use crate::typescript::rules::support::early_errors;
use crate::typescript::{ParsedFile, parsed_in, source_type_of, with_parsed_as};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::{SourceType, Span};
use std::cell::RefCell;

thread_local! {
    static UNREAD: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn is_typescript(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".ts", ".tsx", ".mts", ".cts"]
        .iter()
        .any(|ending| lower.ends_with(ending))
}

/// The file parses with no error but those the compiler leaves to its checker, and as the compiler reads it.
fn clean(parsed: &ParsedFile) -> bool {
    matches!(early_errors::parsed(parsed), early_errors::Verdict::Linted)
}

/// `with_parsed` for a file a rule reads on the side, or `None` when the file does not parse cleanly. A file that is
/// not a script, such as JSON, declares nothing.
pub fn with_side_parsed<R>(path: &str, text: &str, run: impl FnOnce(&ParsedFile) -> R) -> Option<R> {
    let extension = std::path::Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str());
    if !extension.is_some_and(|extension| crate::typescript::EXTENSIONS.contains(&extension)) {
        return Some(with_parsed_as(path, "", source_type_of(path), run));
    }
    let mut run = Some(run);
    let found = read_as(path, text, source_type_of(path), &mut run);
    if found.is_none() && !is_typescript(path) {
        read_as(path, text, SourceType::tsx(), &mut run)
    } else {
        found
    }
}

/// `with_side_parsed` for a file whose tree is kept in `allocator`.
pub fn side_parsed_in<'a>(allocator: &'a Allocator, path: &'a str, text: &'a str) -> Option<ParsedFile<'a>> {
    let read = |source_type| Some(parsed_in(allocator, (path, text), false, source_type)).filter(clean);
    read(source_type_of(path)).or_else(|| {
        if is_typescript(path) {
            None
        } else {
            read(SourceType::tsx())
        }
    })
}

fn named_source_type(path: &str) -> SourceType {
    let has_jsx = [".jsx", ".tsx"]
        .iter()
        .any(|ending| path.to_ascii_lowercase().ends_with(ending));
    source_type_of(path).with_standard(!has_jsx).with_unambiguous(true)
}

/// What oxc's module record keeps of a file whose tree the parser gave up on: the text with everything but its import
/// and export statements blanked, so each keeps its place, and what its `import()` calls hold between the brackets.
pub struct Recorded {
    pub statements: String,
    pub dynamic: Vec<Span>,
}

/// `None` for a file that has a tree.
pub fn recorded(parsed: &ParsedFile) -> Option<Recorded> {
    if !parsed.panicked || !parsed.program.body.is_empty() || !parsed.program.directives.is_empty() {
        return None;
    }
    let allocator = Allocator::default();
    let record = Parser::new(&allocator, parsed.text, named_source_type(parsed.path))
        .parse()
        .module_record;
    let mut kept: Vec<Span> = record
        .requested_modules
        .values()
        .flatten()
        .map(|request| request.statement_span)
        .collect();
    kept.extend(record.indirect_export_entries.iter().map(|entry| entry.statement_span));
    kept.sort_unstable_by_key(|span| span.start);
    kept.dedup();
    let mut statements = String::with_capacity(parsed.text.len());
    for span in kept {
        let blank = (span.start as usize).saturating_sub(statements.len());
        statements.extend(std::iter::repeat_n(' ', blank));
        statements.push_str(parsed.slice(span.start, span.end));
    }
    Some(Recorded {
        statements,
        dynamic: record.dynamic_imports.iter().map(|import| import.module_request).collect(),
    })
}

/// A file read as knip reads it: as oxc takes its extension, so JSX or types in a `.js` file do not parse, a module only
/// when it is written as one, and with whatever tree is left of a file with errors. `None` for one too deep to read.
pub fn with_named_parsed<R>(path: &str, text: &str, run: impl FnOnce(&ParsedFile) -> R) -> Option<R> {
    with_parsed_as(path, text, named_source_type(path), |parsed| {
        let is_deep = parsed.errors.first().is_some_and(|error| error == crate::engine::guard::TOO_DEEP);
        (!is_deep).then(|| run(parsed))
    })
}

fn read_as<R>(
    path: &str,
    text: &str,
    source_type: SourceType,
    run: &mut Option<impl FnOnce(&ParsedFile) -> R>,
) -> Option<R> {
    with_parsed_as(path, text, source_type, |parsed| {
        clean(parsed).then(|| run.take().map(|run| run(parsed))).flatten()
    })
}

/// Whether an unread file is a TypeScript config.
pub fn is_config(file: &str) -> bool {
    file.ends_with(".json")
}

/// Notes that a rule needed a side file it could not read. A TypeScript config among them leaves the linted file
/// unchecked, since every import of it is then unknown, so a config takes the place of a module noted before.
pub fn note_unread(file: &std::path::Path) {
    UNREAD.with(|unread| {
        let mut unread = unread.borrow_mut();
        let known = unread
            .as_deref()
            .is_some_and(|known| is_config(known) || !is_config(&file.to_string_lossy()));
        if !known {
            *unread = Some(file.to_string_lossy().into_owned());
        }
    });
}

/// A side file a rule needed and could not read since the last call, if any: a TypeScript config, else the first.
pub fn take_unread() -> Option<String> {
    UNREAD.with(|unread| unread.borrow_mut().take())
}
