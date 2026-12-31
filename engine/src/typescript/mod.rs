//! TypeScript and JavaScript front end: one oxc parse per file, shared by every check of this language.
pub mod calls;
pub mod client_env;
pub mod context;
mod depth;
pub mod failures;
pub mod functions;
pub mod ignored_falsy;
pub mod import_graph;
pub mod import_scan;
pub mod imported_state;
pub mod imports;
pub mod js_regex;
pub mod knip;
pub mod lines;
pub mod lint_config;
pub mod lint_facts;
pub mod lint_policy;
pub mod lossy_json;
pub mod minimatch;
pub mod missing_routes;
pub mod module_links;
pub mod nest;
pub mod outlived_timeout;
pub mod overwritten;
pub mod payment_amounts;
pub mod renamed;
pub mod request_rules;
pub mod rescanned_stream;
pub mod resolve;
pub mod row_fetches;
pub mod rules;
pub mod runner;
pub mod server_actions;
pub mod settled;
pub mod shared;
pub mod sibling_files;
pub mod skipped_month;
pub mod stale_copy;
pub mod strings;
pub mod structure;
pub mod support;
pub mod tokens;
pub mod tree;
pub mod typed;
pub mod types;
pub mod unchanged_search;
pub mod unicode;
pub mod unrounded_cents;
pub mod value_flow;

use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_parser::config::TokensParserConfig;
use oxc_parser::{ParseOptions, Parser, Token};
use oxc_span::{SourceType, Span};
pub use shared::SharedFile;

pub const EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// One parsed file. The allocator that owns the tree lives as long as the closure given to `with_parsed`.
pub struct ParsedFile<'a> {
    pub path: &'a str,
    pub text: &'a str,
    /// The text as the caller gave it, also where the file is too deep to have a tree and `text` is empty.
    pub written: &'a str,
    pub source_type: SourceType,
    pub program: &'a Program<'a>,
    pub lines: lines::LineTable,
    /// Lexed tokens in source order; empty unless the file was parsed with `with_tokens`.
    pub tokens: &'a [Token],
    /// How this file's string values keep lone surrogate halves.
    pub halves: strings::Halves,
    /// The parser gave up, reported an error that leaves no usable tree, or reads the file another way than the
    /// compiler does. The Node analyzer has to read such a file.
    pub panicked: bool,
    /// There is a tree of the file, if only one the parser recovered past an error: a check that reads what each file
    /// defines uses it.
    pub has_tree: bool,
    pub errors: Vec<String>,
}

impl<'a> ParsedFile<'a> {
    pub fn place(&self, span: Span) -> (usize, usize) {
        self.place_at(span.start)
    }

    /// The line and the column of this offset, from one.
    pub fn place_at(&self, start: u32) -> (usize, usize) {
        (
            self.lines.line(start) as usize,
            self.lines.column_utf16(self.text, start) as usize + 1,
        )
    }

    pub fn slice(&self, start: u32, end: u32) -> &'a str {
        &self.text[start as usize..end as usize]
    }

    /// Scopes, symbols and references, built only for the checks that ask.
    pub fn semantic(&self) -> oxc_semantic::Semantic<'a> {
        oxc_semantic::SemanticBuilder::new().build(self.program).semantic
    }
}

/// The compiler treats `.js` sources as JSX-capable and decides module or script from the content.
pub fn source_type_of(path: &str) -> SourceType {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".d.ts") || lower.ends_with(".d.mts") || lower.ends_with(".d.cts") {
        return SourceType::d_ts();
    }
    match lower.rsplit('.').next() {
        Some("tsx") => SourceType::tsx(),
        Some("ts" | "mts" | "cts") => SourceType::ts(),
        _ => SourceType::unambiguous().with_jsx(true),
    }
}

pub fn with_parsed<R>(path: &str, text: &str, run: impl FnOnce(&ParsedFile) -> R) -> R {
    parsed(path, text, false, run)
}

/// Like `with_parsed`, reading the file as a module whatever its extension says.
pub fn with_parsed_module<R>(path: &str, text: &str, run: impl FnOnce(&ParsedFile) -> R) -> R {
    let allocator = Allocator::default();
    run(&annotated_in(
        &allocator,
        (path, text),
        false,
        source_type_of(path).with_module(true),
    ))
}

/// Like `with_parsed`, reading the file the way `source_type` says.
pub fn with_parsed_as<R>(path: &str, text: &str, source_type: SourceType, run: impl FnOnce(&ParsedFile) -> R) -> R {
    parsed_as(path, text, false, source_type, run)
}

/// Like `with_parsed`, reading the file as TSX whatever its extension says.
pub fn with_parsed_tsx<R>(path: &str, text: &str, run: impl FnOnce(&ParsedFile) -> R) -> R {
    parsed_as(path, text, false, SourceType::tsx(), run)
}

/// Like `with_parsed`, and keeps the tokens the parser lexed.
pub fn with_tokens<R>(path: &str, text: &str, run: impl FnOnce(&ParsedFile) -> R) -> R {
    parsed(path, text, true, run)
}

/// The file as `with_tokens` parses it, its tree kept in `allocator`.
pub fn tokens_in<'a>(allocator: &'a Allocator, path: &'a str, text: &'a str) -> ParsedFile<'a> {
    annotated_in(allocator, (path, text), true, source_type_of(path))
}

fn parsed<R>(path: &str, text: &str, tokens: bool, run: impl FnOnce(&ParsedFile) -> R) -> R {
    let allocator = Allocator::default();
    run(&annotated_in(&allocator, (path, text), tokens, source_type_of(path)))
}

/// The `#!` line of a script, after a byte order mark if the text starts with one.
pub fn hashbang(text: &str) -> Option<std::ops::Range<usize>> {
    let start = text.len() - text.strip_prefix('\u{feff}').unwrap_or(text).len();
    let end = || text.find(['\n', '\r', '\u{2028}', '\u{2029}']).unwrap_or(text.len());
    text[start..].starts_with("#!").then(|| start..end())
}

/// The text with the byte order mark before a `#!` line moved into that line as spaces: oxc reads a hashbang only at
/// the first byte, TypeScript after the mark too. Every later byte keeps its offset.
fn marked_hashbang(text: &str) -> Option<String> {
    text.strip_prefix("\u{feff}#!").map(|rest| format!("#!   {rest}"))
}

fn parsed_as<R>(
    path: &str,
    text: &str,
    tokens: bool,
    source_type: SourceType,
    run: impl FnOnce(&ParsedFile) -> R,
) -> R {
    let allocator = Allocator::default();
    run(&parsed_in(&allocator, (path, text), tokens, source_type))
}

/// The parsed file, whose tree lives in `allocator`. A JavaScript file that parses only with type annotations is
/// read with them, as typescript-estree reads every file.
fn annotated_in<'a>(
    allocator: &'a Allocator,
    source: (&'a str, &'a str),
    tokens: bool,
    source_type: SourceType,
) -> ParsedFile<'a> {
    let file = parsed_in(allocator, source, tokens, source_type);
    if !source_type.is_javascript() || file.errors.is_empty() && !file.panicked {
        return file;
    }
    let annotated = parsed_in(allocator, source, tokens, source_type.with_typescript(true));
    if annotated.errors.is_empty() && !annotated.panicked {
        annotated
    } else {
        file
    }
}

/// The parsed file, whose tree lives in `allocator`, read only as `source_type` says.
fn parsed_in<'a>(
    allocator: &'a Allocator,
    (path, text): (&'a str, &'a str),
    tokens: bool,
    source_type: SourceType,
) -> ParsedFile<'a> {
    let options = ParseOptions {
        preserve_parens: true,
        allow_return_outside_function: true,
        ..ParseOptions::default()
    };
    let read = marked_hashbang(text).map_or(text, |marked| allocator.alloc_str(&marked));
    let deep = depth::text_too_deep(read, source_type, options);
    let written = text;
    let (text, read) = if deep { ("", "") } else { (text, read) };
    let parsed = if tokens {
        Parser::new(allocator, read, source_type)
            .with_options(options)
            .with_config(TokensParserConfig)
            .parse()
    } else {
        Parser::new(allocator, read, source_type).with_options(options).parse()
    };
    let html_comment = parsed.program.comments.iter().any(|comment| {
        let written = &text[comment.span.start as usize..];
        written.starts_with("<!--") || written.starts_with("-->")
    });
    let deep = deep || depth::tree_too_deep(&parsed.program);
    let has_tree = !parsed.fatal_error && !deep;
    let panicked = !has_tree || html_comment;
    let mut errors: Vec<String> = parsed.diagnostics.iter().map(ToString::to_string).collect();
    if deep {
        errors.insert(0, crate::engine::guard::TOO_DEEP.to_string());
    }
    if html_comment {
        errors.push("HTML-like comment".to_string());
    }
    let tokens: &[Token] = allocator.alloc(parsed.tokens);
    let program = allocator.alloc(parsed.program);
    ParsedFile {
        path,
        text,
        written,
        source_type,
        program,
        lines: lines::LineTable::of(text),
        tokens,
        halves: strings::Halves::of(text),
        panicked,
        has_tree,
        errors,
    }
}
