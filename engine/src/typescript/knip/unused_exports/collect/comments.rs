//! `extractImportsFromComments` of `typescript/comments.ts`: the modules that comments name. `import()` types and
//! `@import` tags in block comments, `@jsxImportSource`, the test environment of a file and `<reference>` lines.
use super::{Collector, DEFAULT, How, export_name};
use crate::typescript::knip::unused_exports::imports::{Phase, Site};
use crate::typescript::resolve::with_named_parsed;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
use oxc_span::GetSpan;
use regex::Regex;
use std::sync::LazyLock;

const IMPORT_TAG: &str = "@import";

fn pattern(source: &str) -> Regex {
    Regex::new(source).unwrap_or_else(|problem| crate::cli::fail(&format!("knip comments: {problem}")))
}

static TYPE_IMPORT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"import\(\s*['"]([^'"]+)['"]\s*\)(?:\.((?-u:\w)+))?"#));
static TYPE_TAG: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"@(?:type|typedef|callback|param|arg|argument|property|prop|returns?|yields?|throws?|exception|this|extends|",
        r"augments|implements|enum|template|satisfies|const|constant|member|var|namespace|module)(?-u:\b)"
    ))
});
static JSX_SOURCE: LazyLock<Regex> = LazyLock::new(|| pattern(r"@jsxImportSource\s+(\S+)"));
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| pattern(r#"\s*<reference\s+(types|path)\s*=\s*"([^"]+)"[^/]*/>"#));
static ENVIRONMENT: LazyLock<Regex> = LazyLock::new(|| pattern(r"@(vitest|jest)-environment\s+([@0-9A-Za-z_./-]+)"));

/// The names of the `import()` types in the block comments of a file outside the project.
pub(in crate::typescript::knip) fn named_in_comments(program: &Program, text: &str) -> Vec<String> {
    let blocks = program.comments.iter().filter(|comment| comment.is_block());
    let values = blocks.map(|comment| inner(text, comment.span.start, comment.span.end, true));
    values
        .flat_map(|value| TYPE_IMPORT.captures_iter(value).map(|found| found[1].to_string()))
        .collect()
}

/// The text between the marks of a comment.
fn inner(text: &str, start: u32, end: u32, is_block: bool) -> &str {
    let end = end as usize - if is_block { 2 } else { 0 };
    text.get(start as usize + 2..end).unwrap_or_default()
}

impl Collector<'_> {
    pub(super) fn comments(&mut self, program: &Program) {
        let statements = program.body.first().map(|statement| statement.span().start);
        let directives = program.directives.first().map(|directive| directive.span.start);
        let first = directives.or(statements).unwrap_or(u32::MAX);
        for comment in &program.comments {
            let (start, end) = (comment.span.start, comment.span.end);
            let value = inner(self.text, start, end, comment.is_block());
            if !value.contains(['@', '<']) && !value.contains("import(") {
                continue;
            }
            if comment.is_block() {
                self.type_imports(value, start);
                self.import_tags(value, start);
            }
            if let Some(found) = JSX_SOURCE.captures(value) {
                self.add_import(&found[1], None, None, None, How::Plain, types_at(start));
            }
            if end <= first {
                self.environments(value, start);
            }
            if comment.is_line()
                && let Some(found) = REFERENCE.captures(value)
            {
                if &found[1] == "path" {
                    self.add_optional_import(&found[2], types_at(start));
                } else {
                    self.add_import(&found[2], None, None, None, How::Plain, types_at(start));
                }
            }
        }
    }

    /// Where knip puts what it finds `index` into a comment: that far from the start of the comment, marks included.
    fn place_in(&self, value: &str, start: u32, index: usize) -> u32 {
        let units = value[..index].encode_utf16().count();
        let mut passed = 0;
        let written = self.text.get(start as usize..).unwrap_or_default();
        let end = written.char_indices().find(|(_, character)| {
            let is_reached = passed >= units;
            passed += character.len_utf16();
            is_reached
        });
        start + end.map_or(written.len(), |(at, _)| at) as u32
    }

    fn type_imports(&mut self, value: &str, start: u32) {
        for found in TYPE_IMPORT.captures_iter(value) {
            let index = found.get(0).map_or(0, |whole| whole.start());
            if is_in_type(value, index) {
                let site = types_at(self.place_in(value, start, index));
                let member = found.get(2).map(|member| member.as_str());
                self.add_import(&found[1], member, None, None, How::Plain, site);
            }
        }
    }

    fn import_tags(&mut self, value: &str, start: u32) {
        for (index, _) in value.match_indices(IMPORT_TAG) {
            let next = value.as_bytes().get(index + IMPORT_TAG.len());
            if starts_line(value, index) && next.is_some_and(|&byte| is_space(byte)) {
                let site = types_at(self.place_in(value, start, index));
                self.import_tag(&statement_of(value, index), site);
            }
        }
    }

    /// The first import of the text of an `@import` tag.
    fn import_tag(&mut self, statement: &str, site: Site) {
        let read = with_named_parsed("jsdoc.ts", statement, |parsed| {
            let import = parsed.program.body.iter().find_map(|statement| match statement {
                Statement::ImportDeclaration(import) => Some(import),
                _ => None,
            })?;
            let entries = import.specifiers.iter().flatten().map(|entry| match entry {
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => None,
                ImportDeclarationSpecifier::ImportDefaultSpecifier(it) => {
                    Some((DEFAULT.to_string(), it.local.name.to_string()))
                }
                ImportDeclarationSpecifier::ImportSpecifier(it) => {
                    Some((export_name(&it.imported), it.local.name.to_string()))
                }
            });
            Some((import.source.value.as_str()?.to_string(), entries.collect::<Vec<_>>()))
        });
        let Some((specifier, entries)) = read.flatten() else {
            return;
        };
        if entries.is_empty() {
            self.add_import(&specifier, None, None, None, How::Plain, site);
        }
        for entry in entries {
            match entry {
                Some((imported, local)) => {
                    let alias = (local != imported).then_some(local.as_str());
                    self.add_import(&specifier, Some(&imported), alias, None, How::Plain, site);
                }
                None => self.add_import(&specifier, None, None, None, How::Opaque, site),
            }
        }
    }

    fn environments(&mut self, value: &str, start: u32) {
        for found in ENVIRONMENT.captures_iter(value) {
            let Some(name) = environment(&found[1], &found[2]) else {
                continue;
            };
            let at = self.place_in(value, start, found.get(0).map_or(0, |whole| whole.start()));
            if name.starts_with(['.', '/']) {
                self.add_entry(name, Site::new(at, false, Phase::Comment));
            } else {
                self.add_import(name, None, None, None, How::Plain, Site::new(at, false, Phase::Comment));
            }
        }
    }
}

fn types_at(at: u32) -> Site {
    Site::new(at, true, Phase::Comment)
}

/// `resolveEnvironmentPragma`.
fn environment<'v>(tool: &str, value: &'v str) -> Option<&'v str> {
    match (tool, value) {
        (_, "node") => None,
        ("jest", "jsdom") => Some("jest-environment-jsdom"),
        ("vitest", "edge-runtime") => Some("@edge-runtime/vm"),
        _ => Some(value),
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | b'\r' | b' ')
}

/// `isJsDocTagStart`: only spaces and one star stand before the tag on its line.
fn starts_line(value: &str, index: usize) -> bool {
    let line = value[..index].rfind('\n').map_or(0, |at| at + 1);
    let spaces = |from: usize| {
        let rest = value.as_bytes()[from..].iter();
        from + rest.take_while(|&&byte| is_space(byte)).count()
    };
    let mut at = spaces(line);
    if value.as_bytes().get(at) == Some(&b'*') {
        at = spaces(at + 1);
    }
    at == index
}

/// `getJsDocImportSource`: the lines of the tag without their stars, up to the next tag.
fn statement_of(value: &str, index: usize) -> String {
    let mut source = "import type".to_string();
    let mut rest = &value[index + IMPORT_TAG.len()..];
    while let Some(end) = rest.find('\n') {
        source += &rest[..end];
        let next = rest[end + 1..].trim_start_matches(['\t', '\r', ' ']);
        let next = next
            .strip_prefix('*')
            .map_or(next, |line| line.trim_start_matches(['\t', '\r', ' ']));
        if next.starts_with('@') {
            return source;
        }
        source.push('\n');
        rest = next;
    }
    source + rest
}

/// `isInJsDocTypeExpression`: the braces around `index` open on a line after a tag that takes a type.
fn is_in_type(value: &str, index: usize) -> bool {
    let mut depth = 0;
    for (at, character) in value[..index].char_indices().rev() {
        match character {
            '}' => depth += 1,
            '{' if depth > 0 => depth -= 1,
            '{' => {
                let line = value[..at].rfind('\n').map_or(0, |line| line + 1);
                if TYPE_TAG.is_match(&value[line..at]) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
