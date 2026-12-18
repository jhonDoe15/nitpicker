//! Python structure and class metrics: exact port of `structure_metrics.py` and `class_metrics.py`.
use super::PythonFile;
use crate::engine::FunctionMetric;
use ruff_python_ast::token::TokenKind;
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{
    Decorator, ExceptHandler, Expr, MatchCase, ModModule, Parameters, Pattern, Stmt, StmtClassDef,
    StmtFunctionDef,
};
use ruff_text_size::Ranged;
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};

const LAMBDA: &str = "<lambda>";
const RECORD_DECORATORS: &[&str] = &["dataclass", "s", "attrs", "define", "frozen", "mutable"];
const RECORD_BASES: &[&str] = &["NamedTuple", "TypedDict"];
const ABSTRACT_BASES: &[&str] = &["ABC", "ABCMeta"];

#[derive(Clone, Debug, Serialize)]
pub struct StructureEntry {
    pub file: String,
    pub name: String,
    pub start: usize,
    pub definition: usize,
    #[serde(rename = "bodyStart")]
    pub body_start: usize,
    pub end: usize,
    pub lines: usize,
    pub statements: usize,
    #[serde(rename = "maxControlNesting")]
    pub max_control_nesting: usize,
    pub parameters: usize,
    pub complexity: usize,
    pub overload: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lambda: Option<bool>,
    #[serde(rename = "statementLine", skip_serializing_if = "Option::is_none")]
    pub statement_line: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ClassEntry {
    pub file: String,
    pub name: String,
    pub start: usize,
    pub kind: &'static str,
    pub methods: usize,
    pub fields: usize,
    pub bases: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum SimpleImportEntry {
    Import {
        module: String,
        asname: Option<String>,
    },
    ImportFrom {
        level: u32,
        module: Option<String>,
        name: String,
        asname: Option<String>,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct FileClasses {
    pub classes: Vec<ClassEntry>,
    pub imports: Vec<SimpleImportEntry>,
}

/// 1-based line of `def`/`async def`/`class` (matching Python `ast.lineno`, excluding decorators).
pub fn definition_line(file: &PythonFile, decorators: &[Decorator], range_start: usize, fallback_name_start: usize) -> usize {
    if let Some(last) = decorators.last() {
        for token in file.parsed.tokens().after(last.range().end()) {
            if matches!(token.kind(), TokenKind::Async | TokenKind::Def | TokenKind::Class) {
                return file.lines.line(token.start().to_usize());
            }
        }
        return file.lines.line(fallback_name_start);
    }
    file.lines.line(range_start)
}

/// 1-based line matching Python `ast.lineno` for any statement (excludes decorators on def/class).
pub fn stmt_lineno(file: &PythonFile, stmt: &Stmt) -> usize {
    match stmt {
        Stmt::FunctionDef(f) => definition_line(file, &f.decorator_list, f.range.start().to_usize(), f.name.range.start().to_usize()),
        Stmt::ClassDef(c) => definition_line(file, &c.decorator_list, c.range.start().to_usize(), c.name.range.start().to_usize()),
        other => file.lines.line(other.range().start().to_usize()),
    }
}

/// First line of a statement including decorators (matches `first_line` / `statement_line`).
pub fn first_line(file: &PythonFile, stmt: &Stmt) -> usize {
    file.lines.line(stmt.range().start().to_usize())
}

fn decorator_name(decorator: &Decorator) -> Option<&str> {
    let called = match &decorator.expression {
        Expr::Call(call) => call.func.as_ref(),
        other => other,
    };
    match called {
        Expr::Name(n) => Some(n.id.as_str()),
        Expr::Attribute(a) => Some(a.attr.as_str()),
        _ => None,
    }
}

pub fn has_decorator(decorators: &[Decorator], name: &str) -> bool {
    decorators.iter().any(|d| decorator_name(d) == Some(name))
}

pub fn has_docstring(body: &[Stmt]) -> bool {
    matches!(
        body.first(),
        Some(Stmt::Expr(expr)) if matches!(expr.value.as_ref(), Expr::StringLiteral(_))
    )
}

fn docstring_lines(file: &PythonFile, body: &[Stmt]) -> usize {
    if !has_docstring(body) {
        return 0;
    }
    let first = &body[0];
    let start = file.lines.line(first.range().start().to_usize());
    let end = file.lines.end_line(&file.text, first.range());
    end - start + 1
}

fn body_metrics(body: &[Stmt]) -> (usize, usize) {
    let stmts = if has_docstring(body) { &body[1..] } else { body };
    let mut statements = 0usize;
    let mut deepest = 0usize;
    walk_block_metrics(stmts, 0, &mut statements, &mut deepest);
    (statements, deepest)
}

fn walk_block_metrics(stmts: &[Stmt], depth: usize, statements: &mut usize, deepest: &mut usize) {
    for stmt in stmts {
        *statements += 1;
        match stmt {
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {
                *deepest = (*deepest).max(depth);
            }
            Stmt::If(if_stmt) => {
                let next = depth + 1;
                *deepest = (*deepest).max(next);
                walk_block_metrics(&if_stmt.body, next, statements, deepest);
                for clause in &if_stmt.elif_else_clauses {
                    if clause.test.is_some() {
                        *statements += 1;
                    }
                    walk_block_metrics(&clause.body, next, statements, deepest);
                }
            }
            Stmt::For(f) => {
                let next = depth + 1;
                *deepest = (*deepest).max(next);
                walk_block_metrics(&f.body, next, statements, deepest);
                walk_block_metrics(&f.orelse, next, statements, deepest);
            }
            Stmt::While(w) => {
                let next = depth + 1;
                *deepest = (*deepest).max(next);
                walk_block_metrics(&w.body, next, statements, deepest);
                walk_block_metrics(&w.orelse, next, statements, deepest);
            }
            Stmt::Match(m) => {
                let next = depth + 1;
                *deepest = (*deepest).max(next);
                for case in &m.cases {
                    walk_block_metrics(&case.body, next, statements, deepest);
                }
            }
            Stmt::Try(t) => {
                *deepest = (*deepest).max(depth);
                walk_block_metrics(&t.body, depth, statements, deepest);
                for handler in &t.handlers {
                    let ExceptHandler::ExceptHandler(h) = handler;
                    let next = depth + 1;
                    *deepest = (*deepest).max(next);
                    walk_block_metrics(&h.body, next, statements, deepest);
                }
                walk_block_metrics(&t.orelse, depth, statements, deepest);
                walk_block_metrics(&t.finalbody, depth, statements, deepest);
            }
            Stmt::With(w) => {
                *deepest = (*deepest).max(depth);
                walk_block_metrics(&w.body, depth, statements, deepest);
            }
            _ => {
                *deepest = (*deepest).max(depth);
            }
        }
    }
}

fn is_wildcard(case: &MatchCase) -> bool {
    case.guard.is_none()
        && matches!(&case.pattern, Pattern::MatchAs(pat) if pat.pattern.is_none())
}

struct ComplexityCounter {
    total: usize,
}

impl<'a> Visitor<'a> for ComplexityCounter {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
            Stmt::If(if_stmt) => {
                self.total += 1;
                self.visit_expr(&if_stmt.test);
                self.visit_body(&if_stmt.body);
                for clause in &if_stmt.elif_else_clauses {
                    if let Some(test) = &clause.test {
                        self.total += 1;
                        self.visit_expr(test);
                    }
                    self.visit_body(&clause.body);
                }
            }
            Stmt::For(_) | Stmt::While(_) => {
                self.total += 1;
                walk_stmt(self, stmt);
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Lambda(_) => {}
            Expr::BoolOp(bool_op) => {
                self.total += bool_op.values.len().saturating_sub(1);
                walk_expr(self, expr);
            }
            Expr::If(_) => {
                self.total += 1;
                walk_expr(self, expr);
            }
            _ => walk_expr(self, expr),
        }
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        self.total += 1;
        let ExceptHandler::ExceptHandler(h) = handler;
        if let Some(ty) = &h.type_ {
            self.visit_expr(ty);
        }
        self.visit_body(&h.body);
    }

    fn visit_match_case(&mut self, case: &'a MatchCase) {
        if !is_wildcard(case) {
            self.total += 1;
        }
        if let Some(guard) = &case.guard {
            self.visit_expr(guard);
        }
        self.visit_body(&case.body);
    }

    fn visit_comprehension(&mut self, comp: &'a ruff_python_ast::Comprehension) {
        self.total += 1 + comp.ifs.len();
        self.visit_expr(&comp.target);
        self.visit_expr(&comp.iter);
        for cond in &comp.ifs {
            self.visit_expr(cond);
        }
    }
}

fn complexity_of_body(body: &[Stmt]) -> usize {
    let mut counter = ComplexityCounter { total: 1 };
    counter.visit_body(body);
    counter.total
}

fn complexity_of_expr(expr: &Expr) -> usize {
    let mut counter = ComplexityCounter { total: 1 };
    counter.visit_expr(expr);
    counter.total
}

fn parameter_count(params: Option<&Parameters>, owner_is_class: bool, is_static: bool) -> usize {
    let Some(params) = params else { return 0 };
    let positional = params.posonlyargs.len() + params.args.len();
    let count = positional
        + params.kwonlyargs.len()
        + usize::from(params.vararg.is_some())
        + usize::from(params.kwarg.is_some());
    if owner_is_class && !is_static && positional > 0 {
        count - 1
    } else {
        count
    }
}

struct FunctionCollector<'a> {
    file: &'a PythonFile,
    relative: &'a str,
    entries: Vec<StructureEntry>,
    owners: Vec<(bool, String)>,
    statement_line: usize,
}

impl<'a> FunctionCollector<'a> {
    fn qualified(&self, name: &str) -> String {
        if self.owners.is_empty() {
            name.to_string()
        } else {
            let mut joined = self.owners.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(".");
            joined.push('.');
            joined.push_str(name);
            joined
        }
    }

    fn owner_is_class(&self) -> bool {
        self.owners.last().is_some_and(|(is_class, _)| *is_class)
    }

    fn visit_suite(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            self.visit_stmt_node(stmt);
        }
    }

    fn visit_stmt_node(&mut self, stmt: &Stmt) {
        let prev_stmt_line = self.statement_line;
        self.statement_line = first_line(self.file, stmt);
        match stmt {
            Stmt::FunctionDef(func) => {
                let (statements, deepest) = body_metrics(&func.body);
                let start = self.file.lines.line(func.range.start().to_usize());
                let definition = definition_line(
                    self.file,
                    &func.decorator_list,
                    func.range.start().to_usize(),
                    func.name.range.start().to_usize(),
                );
                let body_start = func.body.first().map_or(definition, |s| stmt_lineno(self.file, s));
                let end = self.file.lines.end_line(&self.file.text, func.range);
                let is_static = has_decorator(&func.decorator_list, "staticmethod");
                self.entries.push(StructureEntry {
                    file: self.relative.to_string(),
                    name: self.qualified(func.name.as_str()),
                    start,
                    definition,
                    body_start,
                    end,
                    lines: end - start + 1 - docstring_lines(self.file, &func.body),
                    statements,
                    max_control_nesting: deepest,
                    parameters: parameter_count(Some(&func.parameters), self.owner_is_class(), is_static),
                    complexity: complexity_of_body(&func.body),
                    overload: has_decorator(&func.decorator_list, "overload"),
                    lambda: None,
                    statement_line: None,
                });
                for decorator in &func.decorator_list {
                    self.visit_expr_node(&decorator.expression, None);
                }
                self.visit_parameters(&func.parameters);
                if let Some(ret) = &func.returns {
                    self.visit_expr_node(ret, None);
                }
                self.owners.push((false, func.name.to_string()));
                self.visit_type_params(func.type_params.as_deref());
                self.visit_suite(&func.body);
                self.owners.pop();
            }
            Stmt::ClassDef(cls) => {
                for decorator in &cls.decorator_list {
                    self.visit_expr_node(&decorator.expression, None);
                }
                if let Some(args) = &cls.arguments {
                    for arg in &args.args {
                        self.visit_expr_node(arg, None);
                    }
                    for kw in &args.keywords {
                        self.visit_expr_node(&kw.value, None);
                    }
                }
                self.owners.push((true, cls.name.to_string()));
                self.visit_type_params(cls.type_params.as_deref());
                self.visit_suite(&cls.body);
                self.owners.pop();
            }
            Stmt::Assign(assign) => {
                for target in &assign.targets {
                    self.visit_expr_node(target, None);
                }
                let lambda_name = if assign.targets.len() == 1 {
                    match &assign.targets[0] {
                        Expr::Name(name) => Some(name.id.as_str()),
                        _ => None,
                    }
                } else {
                    None
                };
                self.visit_expr_node(&assign.value, lambda_name);
            }
            Stmt::AnnAssign(ann) => {
                self.visit_expr_node(&ann.target, None);
                self.visit_expr_node(&ann.annotation, None);
                if let Some(val) = &ann.value {
                    let lambda_name = match ann.target.as_ref() {
                        Expr::Name(name) => Some(name.id.as_str()),
                        _ => None,
                    };
                    self.visit_expr_node(val, lambda_name);
                }
            }
            Stmt::AugAssign(aug) => {
                self.visit_expr_node(&aug.target, None);
                self.visit_expr_node(&aug.value, None);
            }
            Stmt::Return(r) => {
                if let Some(v) = &r.value {
                    self.visit_expr_node(v, None);
                }
            }
            Stmt::Delete(d) => {
                for t in &d.targets {
                    self.visit_expr_node(t, None);
                }
            }
            Stmt::TypeAlias(ta) => {
                self.visit_expr_node(&ta.name, None);
                self.visit_type_params(ta.type_params.as_deref());
                self.visit_expr_node(&ta.value, None);
            }
            Stmt::For(f) => {
                self.visit_expr_node(&f.target, None);
                self.visit_expr_node(&f.iter, None);
                self.visit_suite(&f.body);
                self.visit_suite(&f.orelse);
            }
            Stmt::While(w) => {
                self.visit_expr_node(&w.test, None);
                self.visit_suite(&w.body);
                self.visit_suite(&w.orelse);
            }
            Stmt::If(if_stmt) => {
                self.visit_expr_node(&if_stmt.test, None);
                self.visit_suite(&if_stmt.body);
                for clause in &if_stmt.elif_else_clauses {
                    if let Some(test) = &clause.test {
                        let prev = self.statement_line;
                        self.statement_line = self.file.lines.line(clause.range.start().to_usize());
                        self.visit_expr_node(test, None);
                        self.visit_suite(&clause.body);
                        self.statement_line = prev;
                    } else {
                        self.visit_suite(&clause.body);
                    }
                }
            }
            Stmt::With(w) => {
                for item in &w.items {
                    self.visit_expr_node(&item.context_expr, None);
                    if let Some(vars) = &item.optional_vars {
                        self.visit_expr_node(vars, None);
                    }
                }
                self.visit_suite(&w.body);
            }
            Stmt::Match(m) => {
                self.visit_expr_node(&m.subject, None);
                for case in &m.cases {
                    if let Some(guard) = &case.guard {
                        self.visit_expr_node(guard, None);
                    }
                    self.visit_suite(&case.body);
                }
            }
            Stmt::Raise(r) => {
                if let Some(e) = &r.exc {
                    self.visit_expr_node(e, None);
                }
                if let Some(c) = &r.cause {
                    self.visit_expr_node(c, None);
                }
            }
            Stmt::Try(t) => {
                self.visit_suite(&t.body);
                for handler in &t.handlers {
                    let ExceptHandler::ExceptHandler(h) = handler;
                    if let Some(ty) = &h.type_ {
                        self.visit_expr_node(ty, None);
                    }
                    self.visit_suite(&h.body);
                }
                self.visit_suite(&t.orelse);
                self.visit_suite(&t.finalbody);
            }
            Stmt::Assert(a) => {
                self.visit_expr_node(&a.test, None);
                if let Some(msg) = &a.msg {
                    self.visit_expr_node(msg, None);
                }
            }
            Stmt::Expr(e) => self.visit_expr_node(&e.value, None),
            Stmt::Import(_)
            | Stmt::ImportFrom(_)
            | Stmt::Global(_)
            | Stmt::Nonlocal(_)
            | Stmt::Pass(_)
            | Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::IpyEscapeCommand(_) => {}
        }
        self.statement_line = prev_stmt_line;
    }

    fn visit_parameters(&mut self, params: &Parameters) {
        for p in params.posonlyargs.iter().chain(&params.args).chain(&params.kwonlyargs) {
            if let Some(ann) = &p.parameter.annotation {
                self.visit_expr_node(ann, None);
            }
            if let Some(def) = &p.default {
                self.visit_expr_node(def, None);
            }
        }
        if let Some(v) = &params.vararg {
            if let Some(ann) = &v.annotation {
                self.visit_expr_node(ann, None);
            }
        }
        if let Some(k) = &params.kwarg {
            if let Some(ann) = &k.annotation {
                self.visit_expr_node(ann, None);
            }
        }
    }

    fn visit_expr_node(&mut self, expr: &Expr, assigned_lambda_name: Option<&str>) {
        match expr {
            Expr::Lambda(lam) => {
                let name = assigned_lambda_name.unwrap_or(LAMBDA);
                let start = self.file.lines.line(lam.range.start().to_usize());
                let body_start = self.file.lines.line(lam.body.range().start().to_usize());
                let end = self.file.lines.end_line(&self.file.text, lam.range);
                self.entries.push(StructureEntry {
                    file: self.relative.to_string(),
                    name: self.qualified(name),
                    start,
                    definition: start,
                    body_start,
                    end,
                    lines: end - start + 1,
                    statements: 1,
                    max_control_nesting: 0,
                    parameters: parameter_count(lam.parameters.as_deref(), false, false),
                    complexity: complexity_of_expr(&lam.body),
                    overload: false,
                    lambda: Some(true),
                    statement_line: Some(self.statement_line),
                });
                self.owners.push((false, name.to_string()));
                if let Some(params) = &lam.parameters {
                    self.visit_parameters(params);
                }
                self.visit_expr_node(&lam.body, None);
                self.owners.pop();
            }
            Expr::BoolOp(b) => b.values.iter().for_each(|v| self.visit_expr_node(v, None)),
            Expr::Named(n) => {
                self.visit_expr_node(&n.target, None);
                self.visit_expr_node(&n.value, None);
            }
            Expr::BinOp(b) => {
                self.visit_expr_node(&b.left, None);
                self.visit_expr_node(&b.right, None);
            }
            Expr::UnaryOp(u) => self.visit_expr_node(&u.operand, None),
            Expr::If(i) => {
                self.visit_expr_node(&i.test, None);
                self.visit_expr_node(&i.body, None);
                self.visit_expr_node(&i.orelse, None);
            }
            Expr::Dict(d) => {
                for item in &d.items {
                    if let Some(k) = &item.key {
                        self.visit_expr_node(k, None);
                    }
                    self.visit_expr_node(&item.value, None);
                }
            }
            Expr::Set(s) => s.elts.iter().for_each(|e| self.visit_expr_node(e, None)),
            Expr::List(l) => l.elts.iter().for_each(|e| self.visit_expr_node(e, None)),
            Expr::Tuple(t) => t.elts.iter().for_each(|e| self.visit_expr_node(e, None)),
            Expr::ListComp(c) => {
                self.visit_expr_node(&c.elt, None);
                self.visit_comprehensions(&c.generators);
            }
            Expr::SetComp(c) => {
                self.visit_expr_node(&c.elt, None);
                self.visit_comprehensions(&c.generators);
            }
            Expr::Generator(c) => {
                self.visit_expr_node(&c.elt, None);
                self.visit_comprehensions(&c.generators);
            }
            Expr::DictComp(c) => {
                if let Some(k) = &c.key {
                    self.visit_expr_node(k, None);
                }
                self.visit_expr_node(&c.value, None);
                self.visit_comprehensions(&c.generators);
            }
            Expr::Await(a) => self.visit_expr_node(&a.value, None),
            Expr::Yield(y) => {
                if let Some(v) = &y.value {
                    self.visit_expr_node(v, None);
                }
            }
            Expr::YieldFrom(y) => self.visit_expr_node(&y.value, None),
            Expr::Compare(c) => c.operands.iter().for_each(|o| self.visit_expr_node(o, None)),
            Expr::Call(c) => {
                self.visit_expr_node(&c.func, None);
                for arg in &c.arguments.args {
                    self.visit_expr_node(arg, None);
                }
                for kw in &c.arguments.keywords {
                    self.visit_expr_node(&kw.value, None);
                }
            }
            Expr::FString(f) => {
                for part in f.value.iter() {
                    if let ruff_python_ast::FStringPartRef::FString(fs) = part {
                        self.visit_fstring_elements(&fs.elements);
                    }
                }
            }
            Expr::TString(t) => {
                for ts in t.value.iter() {
                    self.visit_fstring_elements(&ts.elements);
                }
            }
            Expr::Attribute(a) => self.visit_expr_node(&a.value, None),
            Expr::Subscript(s) => {
                self.visit_expr_node(&s.value, None);
                self.visit_expr_node(&s.slice, None);
            }
            Expr::Starred(s) => self.visit_expr_node(&s.value, None),
            Expr::Slice(s) => {
                if let Some(l) = &s.lower {
                    self.visit_expr_node(l, None);
                }
                if let Some(u) = &s.upper {
                    self.visit_expr_node(u, None);
                }
                if let Some(st) = &s.step {
                    self.visit_expr_node(st, None);
                }
            }
            Expr::StringLiteral(_)
            | Expr::BytesLiteral(_)
            | Expr::NumberLiteral(_)
            | Expr::BooleanLiteral(_)
            | Expr::NoneLiteral(_)
            | Expr::EllipsisLiteral(_)
            | Expr::Name(_)
            | Expr::IpyEscapeCommand(_) => {}
        }
    }

    fn visit_comprehensions(&mut self, gens: &[ruff_python_ast::Comprehension]) {
        for comp in gens {
            self.visit_expr_node(&comp.target, None);
            self.visit_expr_node(&comp.iter, None);
            for cond in &comp.ifs {
                self.visit_expr_node(cond, None);
            }
        }
    }

    fn visit_fstring_elements(&mut self, elements: &ruff_python_ast::InterpolatedStringElements) {
        for elem in elements.iter() {
            if let ruff_python_ast::InterpolatedStringElement::Interpolation(interp) = elem {
                self.visit_expr_node(&interp.expression, None);
                if let Some(spec) = &interp.format_spec {
                    self.visit_fstring_elements(&spec.elements);
                }
            }
        }
    }

    fn visit_type_params(&mut self, params: Option<&ruff_python_ast::TypeParams>) {
        let Some(params) = params else { return };
        for tp in &params.type_params {
            match tp {
                ruff_python_ast::TypeParam::TypeVar(tv) => {
                    if let Some(bound) = &tv.bound {
                        self.visit_expr_node(bound, None);
                    }
                    if let Some(default) = &tv.default {
                        self.visit_expr_node(default, None);
                    }
                }
                ruff_python_ast::TypeParam::ParamSpec(ps) => {
                    if let Some(default) = &ps.default {
                        self.visit_expr_node(default, None);
                    }
                }
                ruff_python_ast::TypeParam::TypeVarTuple(tvt) => {
                    if let Some(default) = &tvt.default {
                        self.visit_expr_node(default, None);
                    }
                }
            }
        }
    }
}

pub fn function_entries(file: &PythonFile, relative: &str) -> Vec<StructureEntry> {
    let mut collector = FunctionCollector {
        file,
        relative,
        entries: Vec::new(),
        owners: Vec::new(),
        statement_line: 0,
    };
    collector.visit_suite(&file.parsed.syntax().body);
    collector.entries.sort_by_key(|entry| (entry.start, std::cmp::Reverse(entry.end)));
    collector.entries
}

pub fn engine_metrics(file: &PythonFile, relative: &str) -> Vec<FunctionMetric> {
    function_entries(file, relative)
        .into_iter()
        .map(|entry| FunctionMetric {
            file: entry.file,
            name: entry.name,
            line: entry.start,
            lines: entry.lines,
            cyclomatic: entry.complexity as u32,
            parameters: entry.parameters as u32,
            max_nesting: entry.max_control_nesting as u32,
        })
        .collect()
}

fn written_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Subscript(s) => written_name(&s.value),
        Expr::Attribute(a) => written_name(&a.value).map(|owner| format!("{owner}.{}", a.attr)),
        Expr::Name(n) => Some(n.id.to_string()),
        _ => None,
    }
}

fn last_segment(expr: &Expr) -> String {
    written_name(expr)
        .as_deref()
        .and_then(|name| name.rsplit('.').next())
        .unwrap_or("")
        .to_string()
}

fn self_target(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Attribute(attr) => match attr.value.as_ref() {
            Expr::Name(name) if name.id.as_str() == "self" => Some(attr.attr.as_str()),
            _ => None,
        },
        _ => None,
    }
}

struct SelfAttrCollector {
    names: HashSet<String>,
}

impl<'a> Visitor<'a> for SelfAttrCollector {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if matches!(stmt, Stmt::ClassDef(_)) {
            return;
        }
        match stmt {
            Stmt::Assign(a) => {
                for target in &a.targets {
                    if let Some(attr) = self_target(target) {
                        self.names.insert(attr.to_string());
                    }
                }
            }
            Stmt::AnnAssign(a) => {
                if let Some(attr) = self_target(&a.target) {
                    self.names.insert(attr.to_string());
                }
            }
            Stmt::AugAssign(a) => {
                if let Some(attr) = self_target(&a.target) {
                    self.names.insert(attr.to_string());
                }
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }
}

fn class_kind(node: &StmtClassDef, methods: &[&StmtFunctionDef]) -> &'static str {
    let mut bases = HashSet::new();
    let mut metaclasses = HashSet::new();
    if let Some(args) = &node.arguments {
        for base in &args.args {
            bases.insert(last_segment(base));
        }
        for kw in &args.keywords {
            if kw.arg.as_deref() == Some("metaclass") {
                metaclasses.insert(last_segment(&kw.value));
            }
        }
    }
    if bases.contains("Protocol") {
        return "protocol";
    }
    if RECORD_BASES.iter().any(|b| bases.contains(*b))
        || node.decorator_list.iter().any(|d| decorator_name(d).is_some_and(|n| RECORD_DECORATORS.contains(&n)))
    {
        return "record";
    }
    let has_abstract = ABSTRACT_BASES.iter().any(|b| bases.contains(*b) || metaclasses.contains(*b));
    if has_abstract && methods.iter().all(|m| has_decorator(&m.decorator_list, "abstractmethod")) {
        "interface"
    } else {
        "class"
    }
}

fn class_fields(node: &StmtClassDef, methods: &[&StmtFunctionDef]) -> HashSet<String> {
    let mut fields = HashSet::new();
    for stmt in &node.body {
        if let Stmt::AnnAssign(ann) = stmt {
            if let Expr::Name(name) = ann.target.as_ref() {
                if last_segment(&ann.annotation) != "ClassVar" {
                    fields.insert(name.id.to_string());
                }
            }
        }
    }
    let mut collector = SelfAttrCollector { names: HashSet::new() };
    for method in methods {
        collector.visit_body(&method.body);
    }
    fields.extend(collector.names);
    fields
}

fn collect_classes(file: &PythonFile, relative: &str, stmts: &[Stmt], owners: &mut Vec<String>, out: &mut Vec<ClassEntry>) {
    for stmt in stmts {
        match stmt {
            Stmt::ClassDef(cls) => {
                let methods: Vec<&StmtFunctionDef> = cls
                    .body
                    .iter()
                    .filter_map(|s| match s {
                        Stmt::FunctionDef(f) => Some(f),
                        _ => None,
                    })
                    .collect();
                let kind = class_kind(cls, &methods);
                let counted_methods = methods
                    .iter()
                    .filter(|m| !has_decorator(&m.decorator_list, "overload") && m.name.as_str() != "__init__")
                    .count();
                let fields = if kind == "protocol" || kind == "interface" {
                    0
                } else {
                    class_fields(cls, &methods).len()
                };
                let bases = cls
                    .arguments
                    .as_deref()
                    .map(|args| args.args.iter().filter_map(written_name).collect())
                    .unwrap_or_default();
                let name = if owners.is_empty() {
                    cls.name.to_string()
                } else {
                    format!("{}.{}", owners.join("."), cls.name)
                };
                out.push(ClassEntry {
                    file: relative.to_string(),
                    name,
                    start: file.lines.line(cls.range.start().to_usize()),
                    kind,
                    methods: counted_methods,
                    fields,
                    bases,
                });
                owners.push(cls.name.to_string());
                collect_classes(file, relative, &cls.body, owners, out);
                owners.pop();
            }
            Stmt::FunctionDef(func) => {
                owners.push(func.name.to_string());
                collect_classes(file, relative, &func.body, owners, out);
                owners.pop();
            }
            Stmt::If(if_stmt) => {
                collect_classes(file, relative, &if_stmt.body, owners, out);
                for clause in &if_stmt.elif_else_clauses {
                    collect_classes(file, relative, &clause.body, owners, out);
                }
            }
            Stmt::For(f) => {
                collect_classes(file, relative, &f.body, owners, out);
                collect_classes(file, relative, &f.orelse, owners, out);
            }
            Stmt::While(w) => {
                collect_classes(file, relative, &w.body, owners, out);
                collect_classes(file, relative, &w.orelse, owners, out);
            }
            Stmt::With(w) => collect_classes(file, relative, &w.body, owners, out),
            Stmt::Try(t) => {
                collect_classes(file, relative, &t.body, owners, out);
                for ExceptHandler::ExceptHandler(h) in &t.handlers {
                    collect_classes(file, relative, &h.body, owners, out);
                }
                collect_classes(file, relative, &t.orelse, owners, out);
                collect_classes(file, relative, &t.finalbody, owners, out);
            }
            Stmt::Match(m) => {
                for case in &m.cases {
                    collect_classes(file, relative, &case.body, owners, out);
                }
            }
            _ => {}
        }
    }
}

pub fn class_entries(file: &PythonFile, relative: &str) -> Vec<ClassEntry> {
    let mut out = Vec::new();
    let mut owners = Vec::new();
    collect_classes(file, relative, &file.parsed.syntax().body, &mut owners, &mut out);
    out
}

pub fn simple_import_entries(module: &ModModule) -> Vec<SimpleImportEntry> {
    let mut entries = Vec::new();
    super::walk::bfs(module, |node| {
        if let super::walk::WalkNode::Stmt(stmt) = node {
            match stmt {
                Stmt::Import(imp) => {
                    for alias in &imp.names {
                        entries.push(SimpleImportEntry::Import {
                            module: alias.name.to_string(),
                            asname: alias.asname.as_ref().map(|a| a.to_string()),
                        });
                    }
                }
                Stmt::ImportFrom(imp) => {
                    for alias in &imp.names {
                        entries.push(SimpleImportEntry::ImportFrom {
                            level: imp.level,
                            module: imp.module.as_ref().map(|m| m.to_string()),
                            name: alias.name.to_string(),
                            asname: alias.asname.as_ref().map(|a| a.to_string()),
                        });
                    }
                }
                _ => {}
            }
        }
    });
    entries
}

pub fn file_classes(file: &PythonFile, relative: &str) -> FileClasses {
    FileClasses {
        classes: class_entries(file, relative),
        imports: simple_import_entries(file.parsed.syntax()),
    }
}

/// Computes `structure.json` and `classes.json` entries for a list of `(absolute_path, relative_path)`.
pub fn analyze_files(
    files: &[(std::path::PathBuf, String)],
    version: ruff_python_ast::PythonVersion,
) -> Result<(Vec<StructureEntry>, BTreeMap<String, FileClasses>), String> {
    use rayon::prelude::*;
    enum FileResult {
        Ok(Vec<StructureEntry>, String, FileClasses),
        Skip,
        Fatal(String),
    }
    let per_file: Vec<FileResult> = files
        .par_iter()
        .map(|(path, relative)| {
            let work = || match super::parse_file(path, version) {
                Ok(parsed) => {
                    let funcs = function_entries(&parsed, relative);
                    let classes = file_classes(&parsed, relative);
                    FileResult::Ok(funcs, relative.clone(), classes)
                }
                Err(err) if err == crate::engine::guard::TOO_DEEP => {
                    FileResult::Fatal(format!("{relative}: {err}"))
                }
                Err(_) => FileResult::Skip,
            };
            crate::engine::guard::file("python-structure", relative, work).unwrap_or(FileResult::Skip)
        })
        .collect();
    let mut all_functions = Vec::new();
    let mut all_classes = BTreeMap::new();
    for item in per_file {
        match item {
            FileResult::Ok(funcs, rel, info) => {
                all_functions.extend(funcs);
                all_classes.insert(rel, info);
            }
            FileResult::Skip => {}
            FileResult::Fatal(err) => return Err(err),
        }
    }
    Ok((all_functions, all_classes))
}
