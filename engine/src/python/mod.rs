//! Python on the engine: Ruff's parser crates (`ruff_python_parser`, `ruff_python_ast`, `ruff_python_semantic`,
//! `ruff_text_size`), structure and class facts, import scan, full facts & near-duplicate units, token duplicates,
//! and custom rules with `language: python`.
pub mod cli;
pub mod docs;
pub mod facts;
pub mod imports;
pub mod structure;
pub mod tree;
pub mod units;
pub mod walk;

pub use ruff_python_semantic as semantic;

use crate::engine::guard::NESTING_LIMIT;
use crate::engine::source::Token;
use ruff_python_ast::token::TokenKind;
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_pattern, walk_stmt};
use ruff_python_ast::{Expr, ModModule, Pattern, PythonVersion, Stmt};
use ruff_python_parser::{Mode, ParseOptions, Parsed, parse_unchecked};
use ruff_text_size::{Ranged, TextRange, TextSize};
use std::hash::{Hash, Hasher};
use std::path::Path;

/// A parsed Python source file guaranteed to have zero parse errors and zero unsupported syntax errors.
pub struct PythonFile {
    pub path: String,
    pub text: String,
    pub parsed: Parsed<ModModule>,
    pub lines: LineIndex,
}

/// Maps UTF-8 byte offsets to 1-based lines, 1-based UTF-16 columns, and 0-based UTF-8 byte columns.
#[derive(Clone, Debug)]
pub struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub fn of(text: &str) -> Self {
        let mut starts = vec![0];
        let bytes = text.as_bytes();
        let mut index = 0;
        while index < bytes.len() {
            match bytes[index] {
                b'\n' => {
                    starts.push(index + 1);
                    index += 1;
                }
                b'\r' => {
                    if bytes.get(index + 1) == Some(&b'\n') {
                        starts.push(index + 2);
                        index += 2;
                    } else {
                        starts.push(index + 1);
                        index += 1;
                    }
                }
                _ => index += 1,
            }
        }
        Self { starts }
    }

    pub fn line_count(&self, text: &str) -> usize {
        if text.is_empty() {
            return 0;
        }
        if text.ends_with('\n') || text.ends_with('\r') {
            self.starts.len() - 1
        } else {
            self.starts.len()
        }
    }

    /// 1-based line number of `byte`.
    pub fn line(&self, byte: usize) -> usize {
        self.starts.partition_point(|start| *start <= byte)
    }

    /// 1-based line number of the last character inside `range` (matches Python `ast.end_lineno`).
    pub fn end_line(&self, text: &str, range: TextRange) -> usize {
        let start = range.start().to_usize();
        let end = range.end().to_usize();
        if end <= start {
            return self.line(start);
        }
        let mut probe = end;
        while probe > start && !text.is_char_boundary(probe - 1) {
            probe -= 1;
        }
        self.line(probe.saturating_sub(1).max(start))
    }

    /// 0-based UTF-8 byte offset on its line (matches Python `ast.col_offset`).
    pub fn col_offset(&self, byte: usize) -> usize {
        let line = self.line(byte).saturating_sub(1);
        byte.saturating_sub(self.starts[line])
    }

    /// 1-based `(line, column)` where `column` counts UTF-16 code units (matches engine findings reports).
    pub fn place_utf16(&self, text: &str, byte: usize) -> (usize, usize) {
        let line_idx = self.line(byte).saturating_sub(1);
        let line_start = self.starts[line_idx];
        let clamped = byte.min(text.len());
        let col = text.get(line_start..clamped).map_or(0, |before| before.encode_utf16().count());
        (line_idx + 1, col + 1)
    }

    /// The exact slice of `text` for 1-based lines `first..=last` (with `\n` endings, for Python-compatible tokenizing).
    pub fn line_range_bytes(&self, text: &str, first_line: usize, last_line: usize) -> (usize, usize) {
        let start = self.starts.get(first_line.saturating_sub(1)).copied().unwrap_or(text.len());
        let end = self.starts.get(last_line).copied().unwrap_or(text.len());
        (start.min(text.len()), end.min(text.len()))
    }
}

/// Parses `--target-version` values like `py38`, `py312`, `3.12`, or `312`.
pub fn parse_target_version(raw: &str) -> Result<PythonVersion, String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let stripped = trimmed.strip_prefix("py").unwrap_or(&trimmed);
    let (major, minor) = if let Some((maj, min)) = stripped.split_once('.') {
        (maj.parse::<u8>().ok(), min.parse::<u8>().ok())
    } else if stripped.len() >= 2 && stripped.starts_with('3') {
        (Some(3), stripped[1..].parse::<u8>().ok())
    } else {
        (None, None)
    };
    match (major, minor) {
        (Some(3), Some(min @ 7..=15)) => Ok(PythonVersion { major: 3, minor: min }),
        (Some(3), Some(min)) if min > 15 => Ok(PythonVersion::latest()),
        _ => Err(format!("unknown Python target version {raw:?} (expected py37..py315)")),
    }
}

fn is_utf8_alias(normalized: &str) -> bool {
    matches!(normalized, "utf-8" | "utf8" | "utf-8-sig") || normalized.starts_with("utf-8-")
}

fn normalize_newlines(text: String) -> String {
    if !text.as_bytes().contains(&b'\r') {
        return text;
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            out.push('\n');
            i += if bytes.get(i + 1) == Some(&b'\n') { 2 } else { 1 };
        } else {
            let ch = text[i..].chars().next().expect("valid utf-8");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Detects PEP 263 coding cookie on the first two lines and decodes raw file bytes.
pub fn decode_python_bytes(bytes: &[u8]) -> Result<String, String> {
    if bytes.contains(&0) {
        return Err("source code string cannot contain null bytes".to_string());
    }
    let (has_bom, body) = match bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        Some(rest) => (true, rest),
        None => (false, bytes),
    };
    let declared = detect_coding_cookie(body);
    if has_bom {
        if let Some(enc) = &declared {
            let normalized = enc.to_ascii_lowercase().replace('_', "-");
            if !is_utf8_alias(&normalized) {
                return Err(format!("encoding problem: {enc} with UTF-8 BOM"));
            }
        }
        return std::str::from_utf8(body)
            .map(|s| normalize_newlines(s.to_string()))
            .map_err(|e| format!("invalid UTF-8: {e}"));
    }
    if let Some(enc_name) = declared {
        let normalized = enc_name.to_ascii_lowercase().replace('_', "-");
        if is_utf8_alias(&normalized) {
            return std::str::from_utf8(body)
                .map(|s| normalize_newlines(s.to_string()))
                .map_err(|e| format!("invalid UTF-8: {e}"));
        }
        if matches!(normalized.as_str(), "ascii" | "us-ascii") {
            return if body.is_ascii() {
                Ok(normalize_newlines(String::from_utf8(body.to_vec()).expect("ascii")))
            } else {
                Err(format!("cannot decode file as {enc_name}"))
            };
        }
        if matches!(normalized.as_str(), "latin-1" | "latin1" | "iso-8859-1" | "iso8859-1" | "iso-latin-1" | "l1")
            || normalized.starts_with("latin-1-")
            || normalized.starts_with("iso-8859-1-")
        {
            return Ok(normalize_newlines(body.iter().map(|&byte| byte as char).collect()));
        }
        let encoding = encoding_rs::Encoding::for_label(normalized.as_bytes())
            .or_else(|| encoding_rs::Encoding::for_label(normalized.replace('-', "").as_bytes()))
            .ok_or_else(|| format!("unknown encoding: {enc_name}"))?;
        let (decoded, _, had_errors) = encoding.decode(body);
        if had_errors {
            return Err(format!("cannot decode file as {enc_name}"));
        }
        return Ok(normalize_newlines(decoded.into_owned()));
    }
    std::str::from_utf8(body)
        .map(|s| normalize_newlines(s.to_string()))
        .map_err(|e| format!("invalid UTF-8: {e}"))
}

fn first_two_lines(bytes: &[u8]) -> [Option<&[u8]>; 2] {
    let mut lines = [None, None];
    let mut start = 0;
    for slot in &mut lines {
        if start >= bytes.len() {
            break;
        }
        let mut end = start;
        while end < bytes.len() && bytes[end] != b'\n' && bytes[end] != b'\r' {
            end += 1;
        }
        *slot = Some(&bytes[start..end]);
        if end < bytes.len() {
            start = if bytes[end] == b'\r' && bytes.get(end + 1) == Some(&b'\n') {
                end + 2
            } else {
                end + 1
            };
        } else {
            start = bytes.len();
        }
    }
    lines
}

fn detect_coding_cookie(bytes: &[u8]) -> Option<String> {
    static COOKIE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^[ \t\f]*#.*?coding[:=][ \t]*([-\w.]+)").expect("cookie regex")
    });
    static BLANK_OR_COMMENT: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[ \t\f]*(?:#.*)?$").expect("blank regex"));
    let lines = first_two_lines(bytes);
    for (idx, maybe_line) in lines.into_iter().enumerate() {
        let Some(line) = maybe_line else { break };
        let text = String::from_utf8_lossy(line);
        if let Some(caps) = COOKIE.captures(&text) {
            return Some(caps[1].to_string());
        }
        if idx == 0 && !BLANK_OR_COMMENT.is_match(&text) {
            break;
        }
    }
    None
}

/// Checks whether a parsed module stays within `NESTING_LIMIT` levels of AST nesting.
struct DepthGuard {
    depth: usize,
    exceeded: bool,
}

impl<'a> Visitor<'a> for DepthGuard {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if self.exceeded {
            return;
        }
        self.depth += 1;
        if self.depth > NESTING_LIMIT {
            self.exceeded = true;
        } else {
            walk_stmt(self, stmt);
        }
        self.depth -= 1;
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if self.exceeded {
            return;
        }
        self.depth += 1;
        if self.depth > NESTING_LIMIT {
            self.exceeded = true;
        } else {
            walk_expr(self, expr);
        }
        self.depth -= 1;
    }

    fn visit_pattern(&mut self, pattern: &'a Pattern) {
        if self.exceeded {
            return;
        }
        self.depth += 1;
        if self.depth > NESTING_LIMIT {
            self.exceeded = true;
        } else {
            walk_pattern(self, pattern);
        }
        self.depth -= 1;
    }
}

pub fn within_depth_limit(module: &ModModule) -> bool {
    let mut guard = DepthGuard { depth: 0, exceeded: false };
    guard.visit_body(&module.body);
    !guard.exceeded
}

/// Parses Python source text with strict parse policy: rejects NUL bytes, syntax errors,
/// target-version unsupported syntax, and excessive AST nesting. Never returns a recovered partial tree.
pub fn parse_source(path: impl Into<String>, text: String, version: PythonVersion) -> Result<PythonFile, String> {
    if text.as_bytes().contains(&0) {
        return Err("source code string cannot contain null bytes".to_string());
    }
    let options = ParseOptions::from(Mode::Module).with_target_version(version);
    let parsed = parse_unchecked(&text, options).try_into_module().expect("Mode::Module produces ModModule");
    if let Some(err) = parsed.errors().first() {
        return Err(format!("syntax error: {err}"));
    }
    if let Some(err) = parsed.unsupported_syntax_errors().first() {
        return Err(format!("unsupported syntax for Python {}.{}: {err}", version.major, version.minor));
    }
    if !within_depth_limit(parsed.syntax()) {
        return Err(crate::engine::guard::TOO_DEEP.to_string());
    }
    let lines = LineIndex::of(&text);
    Ok(PythonFile { path: path.into(), text, parsed, lines })
}

/// Reads and parses a Python file from disk with PEP 263 decoding and strict parse policy.
pub fn parse_file(path: &Path, version: PythonVersion) -> Result<PythonFile, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("cannot read: {err}"))?;
    let text = decode_python_bytes(&bytes)?;
    parse_source(path.to_string_lossy().into_owned(), text, version)
}

/// Token stream for `--duplicates <tokens>`, skipping imports, comments, whitespace and layout tokens.
pub fn duplicate_tokens(file: &PythonFile) -> Vec<Token> {
    let import_ranges: Vec<TextRange> = file
        .parsed
        .syntax()
        .body
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::Import(_) | Stmt::ImportFrom(_) => Some(stmt.range()),
            _ => None,
        })
        .collect();
    let in_import = |pos: TextSize| import_ranges.iter().any(|r| r.contains(pos));
    let mut found = Vec::new();
    for token in file.parsed.tokens() {
        if matches!(
            token.kind(),
            TokenKind::Comment
                | TokenKind::Newline
                | TokenKind::NonLogicalNewline
                | TokenKind::Indent
                | TokenKind::Dedent
                | TokenKind::EndOfFile
        ) {
            continue;
        }
        if in_import(token.start()) {
            continue;
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        std::mem::discriminant(&token.kind()).hash(&mut hasher);
        let slice = &file.text[token.range().start().to_usize()..token.range().end().to_usize()];
        slice.hash(&mut hasher);
        found.push(Token {
            kind: hasher.finish() as u32,
            line: file.lines.line(token.start().to_usize()) as u32,
        });
    }
    found
}
