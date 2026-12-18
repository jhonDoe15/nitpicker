//! Python full file facts: exact port of `python_facts.py` and `python_references.py`.
use super::PythonFile;
use super::docs::{DocComment, doc_comments, is_script};
use super::imports::{ImportStatement, imports_of};
use super::units::{NearDuplicateUnit, near_duplicate_units};
use ruff_python_ast::token::TokenKind;
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{Expr, ExprContext, FStringPartRef, InterpolatedStringElement, ModModule, Stmt};
use ruff_text_size::{Ranged, TextRange};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

const PACKAGE_FILE: &str = "__init__.py";
const LOADERS: &[&str] = &["import_module", "__import__"];
const CLOSERS: &[&str] = &[")", "]", "}"];

static MODULE_PATH: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^[A-Za-z_]\w*(\.[A-Za-z_]\w*)*$").expect("module path regex"));

#[derive(Clone, Debug, Serialize)]
pub struct ImportBinding {
    pub kind: &'static str,
    pub module: Option<String>,
    pub level: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum FreeBindingTarget {
    Imported(ImportBinding),
    Local { kind: &'static str },
}

#[derive(Clone, Debug, Serialize)]
pub struct FreeBinding {
    pub name: String,
    pub binding: FreeBindingTarget,
}

#[derive(Clone, Debug, Serialize)]
pub struct Definition {
    pub name: String,
    pub kind: &'static str,
    pub tag: &'static str,
    pub line: usize,
    pub lines: usize,
    pub exported: bool,
    #[serde(rename = "usedLocally")]
    pub used_locally: bool,
    pub literal: bool,
    pub tokens: Vec<String>,
    pub free: Vec<FreeBinding>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Reexport {
    pub name: String,
    pub imported: String,
    pub module: Option<String>,
    pub level: u32,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Exports {
    pub all: Option<Vec<String>>,
    pub reexports: Vec<Reexport>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Reference {
    pub name: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AttributeUse {
    pub binding: ImportBinding,
    pub attributes: Vec<String>,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct FileFacts {
    pub imports: Vec<ImportStatement>,
    pub definitions: Vec<Definition>,
    #[serde(rename = "qualifiedUses")]
    pub qualified_uses: Vec<String>,
    pub exports: Exports,
    pub references: Vec<Reference>,
    #[serde(rename = "attributeUses")]
    pub attribute_uses: Vec<AttributeUse>,
    #[serde(rename = "fetchedNames")]
    pub fetched_names: Vec<String>,
    pub script: bool,
    #[serde(rename = "docComments")]
    pub doc_comments: Vec<DocComment>,
    #[serde(rename = "nearDuplicateUnits")]
    pub near_duplicate_units: Vec<NearDuplicateUnit>,
}

fn is_python_non_printable(c: char) -> bool {
    let code = c as u32;
    matches!(
        code,
        0x0000..=0x001f
            | 0x007f..=0x00a0
            | 0x00ad
            | 0x061c
            | 0x1680
            | 0x2000..=0x200f
            | 0x2028..=0x202f
            | 0x205f..=0x206f
            | 0x3000
            | 0xfeff
            | 0xfff9..=0xfffb
    )
}

/// Formats a string like Python's `repr(str)` (single quotes unless it contains `'` and not `"`).
pub fn python_str_repr(s: &str) -> String {
    let use_double = s.contains('\'') && !s.contains('"');
    let quote = if use_double { '"' } else { '\'' };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' if !use_double => out.push_str("\\'"),
            '"' if use_double => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if is_python_non_printable(c) => {
                let code = c as u32;
                if code <= 0xff {
                    out.push_str(&format!("\\x{code:02x}"));
                } else if code <= 0xffff {
                    out.push_str(&format!("\\u{code:04x}"));
                } else {
                    out.push_str(&format!("\\U{code:08x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Formats bytes like Python's `repr(bytes)`.
pub fn python_bytes_repr(bytes: &[u8]) -> String {
    let use_double = bytes.contains(&b'\'') && !bytes.contains(&b'"');
    let quote = if use_double { '"' } else { '\'' };
    let mut out = String::with_capacity(bytes.len() + 3);
    out.push('b');
    out.push(quote);
    for &b in bytes {
        match b {
            b'\\' => out.push_str("\\\\"),
            b'\'' if !use_double => out.push_str("\\'"),
            b'"' if use_double => out.push_str("\\\""),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0x20..=0x7e => out.push(b as char),
            other => out.push_str(&format!("\\x{other:02x}")),
        }
    }
    out.push(quote);
    out
}

/// Formats float like Python's `repr(float)`.
pub fn python_float_repr(f: f64) -> String {
    if f.is_nan() {
        return "nan".to_string();
    }
    if f.is_infinite() {
        return if f.is_sign_negative() { "-inf".to_string() } else { "inf".to_string() };
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0.0".to_string() } else { "0.0".to_string() };
    }
    let abs = f.abs();
    if !(1e-4..1e16).contains(&abs) {
        let sci = format!("{f:e}");
        if let Some((mantissa, exp)) = sci.split_once('e') {
            let exp_val: i32 = exp.parse().unwrap_or(0);
            let sign = if exp_val < 0 { '-' } else { '+' };
            return format!("{mantissa}e{sign}{:02}", exp_val.abs());
        }
        return sci;
    }
    let s = format!("{f}");
    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
        format!("{s}.0")
    } else {
        s
    }
}

/// Formats a component of Python's `repr(complex)` (drops `.0` on integral values).
pub fn python_complex_part_repr(f: f64) -> String {
    let s = python_float_repr(f);
    s.strip_suffix(".0").unwrap_or(&s).to_string()
}

fn docstring_ranges(stmt: &Stmt) -> Vec<TextRange> {
    struct DocRangeCollector {
        ranges: Vec<TextRange>,
    }
    impl DocRangeCollector {
        fn record_body(&mut self, body: &[Stmt]) {
            if let Some(Stmt::Expr(first)) = body.first() {
                if matches!(first.value.as_ref(), Expr::StringLiteral(_)) {
                    self.ranges.push(first.range);
                }
            }
        }
    }
    impl<'a> Visitor<'a> for DocRangeCollector {
        fn visit_stmt(&mut self, stmt: &'a Stmt) {
            match stmt {
                Stmt::FunctionDef(f) => self.record_body(&f.body),
                Stmt::ClassDef(c) => self.record_body(&c.body),
                Stmt::If(i) => {
                    self.record_body(&i.body);
                    for clause in &i.elif_else_clauses {
                        if clause.test.is_some() {
                            self.record_body(&clause.body);
                        }
                    }
                }
                Stmt::For(f) => self.record_body(&f.body),
                Stmt::While(w) => self.record_body(&w.body),
                Stmt::With(w) => self.record_body(&w.body),
                Stmt::Try(t) => {
                    self.record_body(&t.body);
                    for ruff_python_ast::ExceptHandler::ExceptHandler(h) in &t.handlers {
                        self.record_body(&h.body);
                    }
                }
                Stmt::Match(m) => {
                    for case in &m.cases {
                        self.record_body(&case.body);
                    }
                }
                _ => {}
            }
            walk_stmt(self, stmt);
        }
    }
    let mut collector = DocRangeCollector { ranges: Vec::new() };
    collector.visit_stmt(stmt);
    collector.ranges
}

fn module_string_literal_values(module: &ModModule) -> HashMap<TextRange, String> {
    struct StringMap {
        values: HashMap<TextRange, String>,
    }
    impl<'a> Visitor<'a> for StringMap {
        fn visit_expr(&mut self, expr: &'a Expr) {
            match expr {
                Expr::StringLiteral(s) => {
                    for part in s.value.iter() {
                        self.values.insert(part.range, format!("str:{}", python_str_repr(&part.value)));
                    }
                }
                Expr::BytesLiteral(b) => {
                    for part in b.value.iter() {
                        self.values.insert(part.range, format!("str:{}", python_bytes_repr(&part.value)));
                    }
                }
                Expr::FString(f) => {
                    for part in f.value.iter() {
                        if let FStringPartRef::Literal(lit) = part {
                            self.values.insert(lit.range, format!("str:{}", python_str_repr(&lit.value)));
                        }
                    }
                }
                _ => {}
            }
            walk_expr(self, expr);
        }
    }
    let mut map = StringMap { values: HashMap::new() };
    map.visit_body(&module.body);
    map.values
}

fn push_fstring_middle_tokens(raw: &str, out: &mut Vec<String>) {
    let bytes = raw.as_bytes();
    let mut chunk_start = 0;
    let mut idx = 0;
    while idx + 1 < bytes.len() {
        if (bytes[idx] == b'{' && bytes[idx + 1] == b'{') || (bytes[idx] == b'}' && bytes[idx + 1] == b'}') {
            out.push(raw[chunk_start..=idx].to_string());
            idx += 2;
            chunk_start = idx;
        } else {
            idx += 1;
        }
    }
    if chunk_start < raw.len() {
        out.push(raw[chunk_start..].to_string());
    }
}

fn normalized_tokens(texts: Vec<String>) -> Vec<String> {
    let kept: Vec<String> = texts.into_iter().filter(|t| t != ";").collect();
    let mut out = Vec::with_capacity(kept.len());
    for (idx, tok) in kept.iter().enumerate() {
        if tok == "," && kept.get(idx + 1).is_some_and(|next| CLOSERS.contains(&next.as_str())) {
            continue;
        }
        out.push(tok.clone());
    }
    out
}

fn tokens_of(file: &PythonFile, stmt: &Stmt, strings: &HashMap<TextRange, String>) -> (Vec<String>, usize) {
    let first = file.lines.line(stmt.range().start().to_usize());
    let last = file.lines.end_line(&file.text, stmt.range());
    let (start_byte, end_byte) = file.lines.line_range_bytes(&file.text, first, last);
    let doc_spans = docstring_ranges(stmt);
    let mut texts = Vec::new();
    for tok in file.parsed.tokens() {
        let s = tok.start().to_usize();
        if s < start_byte || s >= end_byte {
            continue;
        }
        if matches!(
            tok.kind(),
            TokenKind::Comment
                | TokenKind::Newline
                | TokenKind::NonLogicalNewline
                | TokenKind::Indent
                | TokenKind::Dedent
                | TokenKind::EndOfFile
        ) {
            continue;
        }
        if doc_spans.iter().any(|span| span.contains(tok.start())) {
            continue;
        }
        if tok.kind() == TokenKind::String {
            if let Some(norm) = strings.get(&tok.range()) {
                texts.push(norm.clone());
                continue;
            }
        }
        let raw = &file.text[tok.range().start().to_usize()..tok.range().end().to_usize()];
        if tok.kind() == TokenKind::FStringMiddle {
            push_fstring_middle_tokens(raw, &mut texts);
            continue;
        }
        texts.push(raw.to_string());
    }
    (normalized_tokens(texts), first)
}

fn is_literal_expr(expr: &Expr) -> bool {
    match expr {
        Expr::StringLiteral(_)
        | Expr::BytesLiteral(_)
        | Expr::NumberLiteral(_)
        | Expr::BooleanLiteral(_)
        | Expr::NoneLiteral(_)
        | Expr::EllipsisLiteral(_) => true,
        Expr::UnaryOp(u) => is_literal_expr(&u.operand),
        Expr::Tuple(t) => t.elts.iter().all(is_literal_expr),
        Expr::List(l) => l.elts.iter().all(is_literal_expr),
        Expr::Set(s) => s.elts.iter().all(is_literal_expr),
        Expr::Dict(d) => d.items.iter().all(|item| {
            item.key.as_ref().is_none_or(is_literal_expr) && is_literal_expr(&item.value)
        }),
        _ => false,
    }
}

fn definition_kind(stmt: &Stmt) -> (&'static str, &'static str) {
    match stmt {
        Stmt::FunctionDef(f) if f.is_async => ("function", "function:async"),
        Stmt::FunctionDef(_) => ("function", "function"),
        Stmt::ClassDef(_) => ("class", "class"),
        Stmt::TypeAlias(_) => ("type", "type"),
        Stmt::AnnAssign(a) => {
            let is_alias = match a.annotation.as_ref() {
                Expr::Name(n) => n.id.as_str() == "TypeAlias",
                Expr::Attribute(attr) => attr.attr.as_str() == "TypeAlias",
                _ => false,
            };
            if is_alias { ("type", "type") } else { ("const", "const") }
        }
        _ => ("const", "const"),
    }
}

fn defined_name(stmt: &Stmt) -> Option<&str> {
    match stmt {
        Stmt::FunctionDef(f) => Some(f.name.as_str()),
        Stmt::ClassDef(c) => Some(c.name.as_str()),
        Stmt::TypeAlias(ta) => match ta.name.as_ref() {
            Expr::Name(n) => Some(n.id.as_str()),
            _ => None,
        },
        Stmt::Assign(a) if a.targets.len() == 1 => match &a.targets[0] {
            Expr::Name(n) => Some(n.id.as_str()),
            _ => None,
        },
        Stmt::AnnAssign(a) if a.value.is_some() => match a.target.as_ref() {
            Expr::Name(n) => Some(n.id.as_str()),
            _ => None,
        },
        _ => None,
    }
}

fn all_names(module: &ModModule) -> Option<Vec<String>> {
    for stmt in &module.body {
        if defined_name(stmt) != Some("__all__") {
            continue;
        }
        let value = match stmt {
            Stmt::Assign(a) => Some(a.value.as_ref()),
            Stmt::AnnAssign(a) => a.value.as_deref(),
            _ => None,
        };
        let elts = match value {
            Some(Expr::List(l)) => &l.elts,
            Some(Expr::Tuple(t)) => &t.elts,
            _ => continue,
        };
        let mut out = Vec::new();
        for elt in elts {
            if let Expr::StringLiteral(s) = elt {
                out.push(s.value.to_str().to_string());
            }
        }
        return Some(out);
    }
    None
}

pub fn import_bindings(module: &ModModule) -> HashMap<String, ImportBinding> {
    let mut bindings = HashMap::new();
    super::walk::bfs(module, |node| {
        let super::walk::WalkNode::Stmt(stmt) = node else { return };
        match stmt {
            Stmt::Import(imp) => {
                for alias in &imp.names {
                    let local = alias
                        .asname
                        .as_deref()
                        .unwrap_or_else(|| alias.name.split('.').next().unwrap_or(""))
                        .to_string();
                    let module_name = if alias.asname.is_some() {
                        alias.name.to_string()
                    } else {
                        local.clone()
                    };
                    bindings.insert(
                        local,
                        ImportBinding { kind: "module", module: Some(module_name), level: 0, name: None },
                    );
                }
            }
            Stmt::ImportFrom(imp) => {
                for alias in &imp.names {
                    if alias.name.as_str() != "*" {
                        let local = alias.asname.as_ref().unwrap_or(&alias.name).to_string();
                        bindings.insert(
                            local,
                            ImportBinding {
                                kind: "import",
                                module: imp.module.as_ref().map(|m| m.to_string()),
                                level: imp.level,
                                name: Some(alias.name.to_string()),
                            },
                        );
                    }
                }
            }
            _ => {}
        }
    });
    bindings
}

fn loaded_names(stmt: &Stmt) -> BTreeSet<String> {
    struct LoadCollector {
        names: BTreeSet<String>,
    }
    impl<'a> Visitor<'a> for LoadCollector {
        fn visit_expr(&mut self, expr: &'a Expr) {
            if let Expr::Name(n) = expr {
                if matches!(n.ctx, ExprContext::Load) {
                    self.names.insert(n.id.to_string());
                }
            }
            walk_expr(self, expr);
        }
    }
    let mut collector = LoadCollector { names: BTreeSet::new() };
    collector.visit_stmt(stmt);
    collector.names
}

fn free_bindings(
    stmt: &Stmt,
    name: &str,
    module_names: &HashSet<&str>,
    bindings: &HashMap<String, ImportBinding>,
) -> Vec<FreeBinding> {
    let mut free = Vec::new();
    for used in loaded_names(stmt) {
        if used == name {
            continue;
        }
        if let Some(binding) = bindings.get(&used) {
            free.push(FreeBinding { name: used, binding: FreeBindingTarget::Imported(binding.clone()) });
        } else if module_names.contains(used.as_str()) {
            free.push(FreeBinding { name: used, binding: FreeBindingTarget::Local { kind: "local" } });
        }
    }
    free
}

fn is_bare_overload(decorators: &[ruff_python_ast::Decorator]) -> bool {
    decorators.iter().any(|dec| match &dec.expression {
        Expr::Name(n) => n.id.as_str() == "overload",
        Expr::Attribute(a) => a.attr.as_str() == "overload",
        _ => false,
    })
}

fn definitions_of(file: &PythonFile, bindings: &HashMap<String, ImportBinding>) -> Vec<Definition> {
    let module = file.parsed.syntax();
    let strings = module_string_literal_values(module);
    let exported_names = all_names(module);
    let named: Vec<(&Stmt, &str)> = module
        .body
        .iter()
        .filter_map(|stmt| defined_name(stmt).filter(|n| *n != "__all__").map(|n| (stmt, n)))
        .collect();
    let module_names: HashSet<&str> = named.iter().map(|(_, n)| *n).collect();
    let body_loads: Vec<BTreeSet<String>> = module.body.iter().map(loaded_names).collect();

    let mut found = Vec::new();
    let mut overloads: HashMap<String, Vec<String>> = HashMap::new();
    for (stmt, name) in named {
        if let Stmt::FunctionDef(f) = stmt {
            if is_bare_overload(&f.decorator_list) {
                let (toks, _) = tokens_of(file, stmt, &strings);
                overloads.entry(name.to_string()).or_default().extend(toks);
                continue;
            }
        }
        let (kind, tag) = definition_kind(stmt);
        let (mut tokens, first) = tokens_of(file, stmt, &strings);
        if let Some(mut pre) = overloads.remove(name) {
            pre.extend(tokens);
            tokens = pre;
        }
        let value = match stmt {
            Stmt::Assign(a) => Some(a.value.as_ref()),
            Stmt::AnnAssign(a) => a.value.as_deref(),
            _ => None,
        };
        let end = file.lines.end_line(&file.text, stmt.range());
        let used_locally = module
            .body
            .iter()
            .zip(&body_loads)
            .any(|(other, loads)| !std::ptr::eq(other, stmt) && loads.contains(name));
        let exported = !name.starts_with('_')
            && exported_names.as_ref().is_none_or(|list| list.iter().any(|x| x == name));
        found.push(Definition {
            name: name.to_string(),
            kind,
            tag,
            line: first,
            lines: end.saturating_sub(first) + 1,
            exported,
            used_locally,
            literal: kind == "const" && value.is_some_and(is_literal_expr),
            tokens,
            free: free_bindings(stmt, name, &module_names, bindings),
        });
    }
    found
}

fn qualified_uses(module: &ModModule, bindings: &HashMap<String, ImportBinding>) -> Vec<String> {
    struct QualCollector<'a> {
        bindings: &'a HashMap<String, ImportBinding>,
        uses: BTreeSet<String>,
    }
    impl<'a> Visitor<'a> for QualCollector<'_> {
        fn visit_expr(&mut self, expr: &'a Expr) {
            if let Expr::Attribute(attr) = expr {
                if let Expr::Name(base) = attr.value.as_ref() {
                    if self.bindings.contains_key(base.id.as_str()) {
                        self.uses.insert(format!("{}.{}", base.id, attr.attr));
                    }
                }
            }
            walk_expr(self, expr);
        }
    }
    let mut collector = QualCollector { bindings, uses: BTreeSet::new() };
    collector.visit_body(&module.body);
    collector.uses.into_iter().collect()
}

fn reexports_of(file: &PythonFile, relative: &str, exported_names: Option<&[String]>) -> Vec<Reexport> {
    let is_package = relative.ends_with(PACKAGE_FILE);
    let mut found = Vec::new();
    for stmt in &file.parsed.syntax().body {
        let Stmt::ImportFrom(imp) = stmt else { continue };
        for alias in &imp.names {
            let bound = alias.asname.as_ref().unwrap_or(&alias.name);
            let listed = exported_names
                .is_some_and(|list| list.iter().any(|x| x == bound.as_str()) || alias.name.as_str() == "*");
            if listed || (is_package && exported_names.is_none() && !bound.starts_with('_')) {
                found.push(Reexport {
                    name: bound.to_string(),
                    imported: alias.name.to_string(),
                    module: imp.module.as_ref().map(|m| m.to_string()),
                    level: imp.level,
                    line: file.lines.line(imp.range.start().to_usize()),
                });
            }
        }
    }
    found
}

fn called_name(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Attribute(a) => Some(a.attr.as_str()),
        Expr::Name(n) => Some(n.id.as_str()),
        _ => None,
    }
}

fn loaded_path(arg: &Expr) -> Option<String> {
    match arg {
        Expr::StringLiteral(s) => {
            let val = s.value.to_str();
            MODULE_PATH.is_match(val).then(|| val.to_string())
        }
        Expr::FString(f) => {
            let mut prefix = String::new();
            'parts: for part in f.value.iter() {
                match part {
                    FStringPartRef::Literal(l) => prefix.push_str(&l.value),
                    FStringPartRef::FString(fs) => {
                        for el in fs.elements.iter() {
                            match el {
                                InterpolatedStringElement::Literal(l) => prefix.push_str(&l.value),
                                InterpolatedStringElement::Interpolation(_) => break 'parts,
                            }
                        }
                    }
                }
            }
            let stripped = prefix.strip_suffix('.')?;
            MODULE_PATH.is_match(stripped).then(|| format!("{prefix}*"))
        }
        _ => None,
    }
}

fn references_of(file: &PythonFile) -> Vec<Reference> {
    let mut loads: Vec<(String, usize)> = Vec::new();
    let mut seen_loads: HashSet<String> = HashSet::new();
    let mut strings: Vec<(String, usize)> = Vec::new();
    let mut seen_strings: HashSet<String> = HashSet::new();

    super::walk::bfs(file.parsed.syntax(), |node| match node {
        super::walk::WalkNode::Expr(Expr::Call(call)) => {
            if called_name(&call.func).is_some_and(|n| LOADERS.contains(&n)) {
                if let Some(arg) = call.arguments.args.first() {
                    if let Some(path) = loaded_path(arg) {
                        if seen_loads.insert(path.clone()) {
                            loads.push((path, file.lines.line(call.range().start().to_usize())));
                        }
                    }
                }
            }
        }
        super::walk::WalkNode::Expr(Expr::StringLiteral(s)) => {
            let val = s.value.to_str();
            if val.contains('.') && MODULE_PATH.is_match(val) && seen_strings.insert(val.to_string()) {
                strings.push((val.to_string(), file.lines.line(s.range.start().to_usize())));
            }
        }
        super::walk::WalkNode::StringPiece(val, range) => {
            if val.contains('.') && MODULE_PATH.is_match(val) && seen_strings.insert((*val).to_string()) {
                strings.push(((*val).to_string(), file.lines.line(range.start().to_usize())));
            }
        }
        _ => {}
    });

    let mut out: Vec<Reference> = loads
        .into_iter()
        .map(|(name, line)| Reference { name, line, dynamic: Some(true) })
        .collect();
    for (name, line) in strings {
        if !seen_loads.contains(&name) {
            out.push(Reference { name, line, dynamic: None });
        }
    }
    out
}

fn fetched_names(module: &ModModule) -> Vec<String> {
    struct FetchCollector {
        names: BTreeSet<String>,
    }
    impl<'a> Visitor<'a> for FetchCollector {
        fn visit_expr(&mut self, expr: &'a Expr) {
            if let Expr::Call(call) = expr {
                if matches!(call.func.as_ref(), Expr::Name(n) if n.id.as_str() == "getattr")
                    && call.arguments.args.len() >= 2
                {
                    if let Expr::StringLiteral(s) = &call.arguments.args[1] {
                        self.names.insert(s.value.to_str().to_string());
                    }
                }
            }
            walk_expr(self, expr);
        }
    }
    let mut collector = FetchCollector { names: BTreeSet::new() };
    collector.visit_body(&module.body);
    collector.names.into_iter().collect()
}

fn attribute_chain(mut expr: &Expr) -> (Option<&str>, Vec<String>) {
    let mut parts = Vec::new();
    while let Expr::Attribute(attr) = expr {
        parts.push(attr.attr.to_string());
        expr = &attr.value;
    }
    parts.reverse();
    let root = match expr {
        Expr::Name(n) => Some(n.id.as_str()),
        _ => None,
    };
    (root, parts)
}

fn attribute_uses(file: &PythonFile, bindings: &HashMap<String, ImportBinding>) -> Vec<AttributeUse> {
    let mut order: Vec<Vec<String>> = Vec::new();
    let mut found: BTreeMap<Vec<String>, (ImportBinding, usize)> = BTreeMap::new();
    super::walk::bfs(file.parsed.syntax(), |node| {
        if let super::walk::WalkNode::Expr(expr @ Expr::Attribute(attr)) = node {
            let (root, parts) = attribute_chain(expr);
            if let Some(root) = root {
                if let Some(binding) = bindings.get(root) {
                    if binding.kind == "module" || binding.kind == "import" {
                        let mut key = Vec::with_capacity(parts.len() + 1);
                        key.push(root.to_string());
                        key.extend(parts);
                        if !found.contains_key(&key) {
                            let line = file.lines.line(attr.range.start().to_usize());
                            found.insert(key.clone(), (binding.clone(), line));
                            order.push(key);
                        }
                    }
                }
            }
        }
    });
    order
        .into_iter()
        .filter_map(|key| {
            let (binding, line) = found.remove(&key)?;
            Some(AttributeUse { binding, attributes: key[1..].to_vec(), line })
        })
        .collect()
}

pub fn facts_of(file: &PythonFile, relative: &str) -> FileFacts {
    let module = file.parsed.syntax();
    let imports = imports_of(file, relative);
    let bindings = import_bindings(module);
    let exported_names = all_names(module);
    let reexports = reexports_of(file, relative, exported_names.as_deref());
    let near_duplicate_units = near_duplicate_units(file, &bindings, relative);
    FileFacts {
        imports,
        definitions: definitions_of(file, &bindings),
        qualified_uses: qualified_uses(module, &bindings),
        exports: Exports { all: exported_names, reexports },
        references: references_of(file),
        attribute_uses: attribute_uses(file, &bindings),
        fetched_names: fetched_names(module),
        script: is_script(module),
        doc_comments: doc_comments(file),
        near_duplicate_units,
    }
}
