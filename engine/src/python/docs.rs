//! Python docstrings and script guard detection: exact port of `python_docs.py`.
use super::PythonFile;
use ruff_python_ast::{ExceptHandler, Expr, ModModule, Stmt};
use ruff_text_size::Ranged;
use serde::Serialize;
use std::sync::LazyLock;

static FIELD_LIST: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"^:(?:param|parameter|arg|argument|key|keyword|type|raises?|except|exception|returns?|rtype|yields?|ytype|var|ivar|cvar|vartype|meta)\b",
    )
    .expect("field list regex")
});

static SECTION: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"^(?:Args|Arguments|Parameters|Params|Returns?|Yields?|Raises|Examples?|Notes?|Attributes|See Also|Warnings?|Warns|Todo|References|Other Parameters|Keyword Args|Keyword Arguments|Methods)(?:\s+[\w.]+)?:(?:\s+(.*))?$",
    )
    .expect("section regex")
});

static UNDERLINE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^-{3,}\s*$").expect("underline regex"));
static CODE_FENCE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^(?:```|~~~)").expect("code fence regex"));
static NON_PROSE_DIRECTIVE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"^\.\.\s+(?:code-block|code|sourcecode|doctest|testcode|testoutput|versionadded|versionchanged|versionremoved|deprecated)::",
    )
    .expect("non-prose directive regex")
});
static DIRECTIVE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^\.\.\s+[\w:-]+::").expect("directive regex"));
static HAS_TEXT: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\w").expect("has text regex"));
static FIELD_PREFIX: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^:[^:]+:").expect("field prefix regex"));

const DOCTEST: &str = ">>>";

#[derive(Clone, Debug, Serialize)]
pub struct DocComment {
    pub line: usize,
    pub span: [usize; 2],
    pub only: bool,
    pub name: String,
    pub qualifier: String,
    pub lines: Vec<String>,
    pub detailed: bool,
}

/// Exact port of Python `inspect.cleandoc` (used by `ast.get_docstring(node, clean=True)`).
pub fn cleandoc(doc: &str) -> String {
    let expanded = expand_tabs(doc, 8);
    let raw_lines: Vec<&str> = expanded.split('\n').collect();
    if raw_lines.is_empty() {
        return String::new();
    }
    let mut margin = usize::MAX;
    for line in raw_lines.iter().skip(1) {
        let stripped = line.trim_start();
        if !stripped.is_empty() {
            let indent = line.len() - stripped.len();
            if indent < margin {
                margin = indent;
            }
        }
    }
    let mut out: Vec<String> = Vec::with_capacity(raw_lines.len());
    out.push(raw_lines[0].trim_start().to_string());
    for line in raw_lines.iter().skip(1) {
        if margin < usize::MAX {
            let cut = margin.min(line.len());
            let slice = if line.is_char_boundary(cut) { &line[cut..] } else { line.trim_start() };
            out.push(slice.trim_end().to_string());
        } else {
            out.push(line.trim_end().to_string());
        }
    }
    if let Some(first) = out.first_mut() {
        *first = first.trim_end().to_string();
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    while out.first().is_some_and(|l| l.is_empty()) {
        out.remove(0);
    }
    out.join("\n")
}

fn expand_tabs(text: &str, tabsize: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut col = 0usize;
    for ch in text.chars() {
        match ch {
            '\t' => {
                let spaces = tabsize - (col % tabsize);
                for _ in 0..spaces {
                    out.push(' ');
                }
                col += spaces;
            }
            '\n' | '\r' => {
                out.push(ch);
                col = 0;
            }
            _ => {
                out.push(ch);
                col += 1;
            }
        }
    }
    out
}

fn starts_section(lines: &[&str], index: usize) -> bool {
    let line = lines[index];
    let following = lines.get(index + 1).map(|s| s.trim()).unwrap_or("");
    FIELD_LIST.is_match(line)
        || SECTION.is_match(line)
        || (!line.is_empty() && UNDERLINE.is_match(following))
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn opens_literal_block(line: &str) -> bool {
    line.ends_with("::") && !DIRECTIVE.is_match(line)
}

fn split_docstring(docstring: &str) -> (Vec<String>, Vec<String>) {
    let raw: Vec<&str> = docstring.split('\n').collect();
    let lines: Vec<&str> = raw.iter().map(|line| line.trim()).collect();
    let mut prose: Vec<String> = Vec::new();
    let mut code: Vec<String> = Vec::new();
    let mut block: Option<usize> = None;
    let mut fenced = false;
    let mut doctest = false;
    for (index, &line) in lines.iter().enumerate() {
        let indent = indent_of(raw[index]);
        if (block.is_some_and(|b| line.is_empty() || indent > b)) || (doctest && !line.is_empty()) {
            code.push(line.to_string());
            continue;
        }
        block = None;
        doctest = false;
        if CODE_FENCE.is_match(line) || fenced {
            fenced = fenced != CODE_FENCE.is_match(line);
            code.push(line.to_string());
        } else if line.starts_with(DOCTEST) {
            doctest = true;
            code.push(line.to_string());
        } else if starts_section(&lines, index) {
            code.extend(lines[index..].iter().map(|s| (*s).to_string()));
            return (prose, code);
        } else if NON_PROSE_DIRECTIVE.is_match(line) {
            block = Some(indent);
            code.push(line.to_string());
        } else {
            block = if opens_literal_block(line) { Some(indent) } else { None };
            if !line.is_empty() {
                prose.push(line.to_string());
            }
        }
    }
    (prose, code)
}

fn content_of(lines: &[String], index: usize) -> String {
    let line = &lines[index];
    let following = lines.get(index + 1).map(String::as_str).unwrap_or("");
    if let Some(caps) = SECTION.captures(line) {
        return caps.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
    }
    if UNDERLINE.is_match(line) || UNDERLINE.is_match(following) {
        return String::new();
    }
    FIELD_PREFIX.replace(line, "").into_owned()
}

fn has_content(lines: &[String]) -> bool {
    (0..lines.len()).any(|index| HAS_TEXT.is_match(&content_of(lines, index)))
}

fn docstring_of(body: &[Stmt]) -> Option<(&Stmt, String)> {
    let first = body.first()?;
    let Stmt::Expr(expr) = first else { return None };
    let Expr::StringLiteral(lit) = expr.value.as_ref() else { return None };
    let cleaned = cleandoc(lit.value.to_str());
    if cleaned.is_empty() { None } else { Some((first, cleaned)) }
}

fn collect_docs(file: &PythonFile, stmts: &[Stmt], scope: &mut Vec<String>, out: &mut Vec<DocComment>) {
    for stmt in stmts {
        match stmt {
            Stmt::FunctionDef(f) => {
                scope.push(f.name.to_string());
                if let Some((first, cleaned)) = docstring_of(&f.body) {
                    let (prose, other) = split_docstring(&cleaned);
                    let start = file.lines.line(first.range().start().to_usize());
                    let end = file.lines.end_line(&file.text, first.range());
                    out.push(DocComment {
                        line: start,
                        span: [start, end],
                        only: f.body.len() == 1,
                        name: f.name.to_string(),
                        qualifier: scope.join("."),
                        lines: prose,
                        detailed: has_content(&other),
                    });
                }
                collect_docs(file, &f.body, scope, out);
                scope.pop();
            }
            Stmt::ClassDef(c) => {
                scope.push(c.name.to_string());
                if let Some((first, cleaned)) = docstring_of(&c.body) {
                    let (prose, other) = split_docstring(&cleaned);
                    let start = file.lines.line(first.range().start().to_usize());
                    let end = file.lines.end_line(&file.text, first.range());
                    out.push(DocComment {
                        line: start,
                        span: [start, end],
                        only: c.body.len() == 1,
                        name: c.name.to_string(),
                        qualifier: scope.join("."),
                        lines: prose,
                        detailed: has_content(&other),
                    });
                }
                collect_docs(file, &c.body, scope, out);
                scope.pop();
            }
            Stmt::If(i) => {
                collect_docs(file, &i.body, scope, out);
                for clause in &i.elif_else_clauses {
                    collect_docs(file, &clause.body, scope, out);
                }
            }
            Stmt::For(f) => {
                collect_docs(file, &f.body, scope, out);
                collect_docs(file, &f.orelse, scope, out);
            }
            Stmt::While(w) => {
                collect_docs(file, &w.body, scope, out);
                collect_docs(file, &w.orelse, scope, out);
            }
            Stmt::With(w) => collect_docs(file, &w.body, scope, out),
            Stmt::Try(t) => {
                collect_docs(file, &t.body, scope, out);
                for ExceptHandler::ExceptHandler(h) in &t.handlers {
                    collect_docs(file, &h.body, scope, out);
                }
                collect_docs(file, &t.orelse, scope, out);
                collect_docs(file, &t.finalbody, scope, out);
            }
            Stmt::Match(m) => {
                for case in &m.cases {
                    collect_docs(file, &case.body, scope, out);
                }
            }
            _ => {}
        }
    }
}

pub fn doc_comments(file: &PythonFile) -> Vec<DocComment> {
    let mut found = Vec::new();
    let mut scope = Vec::new();
    collect_docs(file, &file.parsed.syntax().body, &mut scope, &mut found);
    found.sort_by_key(|entry| entry.line);
    found
}

fn is_main_guard(stmt: &Stmt) -> bool {
    let Stmt::If(if_stmt) = stmt else { return false };
    let Expr::Compare(cmp) = if_stmt.test.as_ref() else { return false };
    if cmp.ops.len() != 1 || cmp.operands.len() != 2 {
        return false;
    }
    matches!(&cmp.operands[0], Expr::Name(n) if n.id.as_str() == "__name__")
        && matches!(&cmp.operands[1], Expr::StringLiteral(s) if s.value.to_str() == "__main__")
}

pub fn is_script(module: &ModModule) -> bool {
    module.body.iter().any(is_main_guard)
}
