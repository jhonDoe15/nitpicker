//! Python near-duplicate canonical units: exact port of `languages/python/adapters/facts/trees/`.
use super::PythonFile;
use super::facts::{ImportBinding, python_bytes_repr, python_float_repr, python_str_repr};
use ruff_python_ast::token::TokenKind;
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_pattern, walk_stmt};
use ruff_python_ast::{
    BoolOp, CmpOp, Comprehension, ElifElseClause, ExceptHandler, Expr, ExprContext, FStringPartRef,
    InterpolatedStringElement, Keyword, MappingPatternItem, MatchCase, ModModule, Number, Operator,
    Parameter, Parameters, Pattern, Singleton, Stmt, StmtFunctionDef, UnaryOp,
};
use ruff_text_size::{Ranged, TextRange};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

const SNIPPET_LENGTH: usize = 60;
const ELLIPSIS: &str = "...";
const SNIPPET_KINDS: &[&str] = &[
    "call", "new", "member", "index", "binary", "unary", "update", "assign", "conditional",
    "lambda", "expression",
];
const STATEMENT_KINDS: &[&str] = &[
    "declare", "evaluate", "if", "return", "throw", "break", "continue", "for", "foreach", "while",
    "block", "statement",
];

#[derive(Clone, Debug, Serialize)]
pub struct NearDuplicateUnit {
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub tokens: usize,
    #[serde(rename = "final")]
    pub is_final: bool,
    pub tree: Value,
}

fn none_node() -> Value {
    json!({ "kind": "none", "children": [] })
}

fn flat(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_ws = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(ch);
            in_ws = false;
        }
    }
    out
}

fn shortened(text: &str) -> String {
    let line = flat(text);
    if line.chars().count() <= SNIPPET_LENGTH {
        line
    } else {
        let take = SNIPPET_LENGTH - ELLIPSIS.len();
        let prefix: String = line.chars().take(take).collect();
        format!("{prefix}{ELLIPSIS}")
    }
}

fn strip_ws(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn op_str(op: Operator) -> &'static str {
    match op {
        Operator::Add => "+",
        Operator::Sub => "-",
        Operator::Mult => "*",
        Operator::Div => "/",
        Operator::FloorDiv => "//",
        Operator::Mod => "%",
        Operator::Pow => "**",
        Operator::MatMult => "@",
        Operator::LShift => "<<",
        Operator::RShift => ">>",
        Operator::BitOr => "|",
        Operator::BitXor => "^",
        Operator::BitAnd => "&",
    }
}

fn bool_op_str(op: BoolOp) -> &'static str {
    match op {
        BoolOp::And => "&&",
        BoolOp::Or => "||",
    }
}

fn unary_op_str(op: UnaryOp) -> &'static str {
    match op {
        UnaryOp::Not => "!",
        UnaryOp::USub => "-",
        UnaryOp::UAdd => "+",
        UnaryOp::Invert => "~",
    }
}

fn cmp_op_str(op: CmpOp) -> &'static str {
    match op {
        CmpOp::Eq => "==",
        CmpOp::NotEq => "!=",
        CmpOp::Lt => "<",
        CmpOp::LtE => "<=",
        CmpOp::Gt => ">",
        CmpOp::GtE => ">=",
        CmpOp::Is => "is",
        CmpOp::IsNot => "is not",
        CmpOp::In => "in",
        CmpOp::NotIn => "not in",
    }
}

fn bound_names(func: &StmtFunctionDef) -> HashSet<String> {
    struct BoundCollector {
        func_start: ruff_text_size::TextSize,
        bound: HashSet<String>,
        released: HashSet<String>,
    }

    impl<'a> Visitor<'a> for BoundCollector {
        fn visit_parameter(&mut self, param: &'a Parameter) {
            self.bound.insert(param.name.to_string());
            if let Some(ann) = &param.annotation {
                self.visit_expr(ann);
            }
        }

        fn visit_expr(&mut self, expr: &'a Expr) {
            if let Expr::Name(n) = expr {
                if matches!(n.ctx, ExprContext::Store | ExprContext::Del) {
                    self.bound.insert(n.id.to_string());
                }
            }
            walk_expr(self, expr);
        }

        fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
            let ExceptHandler::ExceptHandler(h) = handler;
            if let Some(name) = &h.name {
                self.bound.insert(name.to_string());
            }
            if let Some(ty) = &h.type_ {
                self.visit_expr(ty);
            }
            self.visit_body(&h.body);
        }

        fn visit_stmt(&mut self, stmt: &'a Stmt) {
            match stmt {
                Stmt::FunctionDef(f) if f.range.start() != self.func_start => {
                    self.bound.insert(f.name.to_string());
                }
                Stmt::ClassDef(c) => {
                    self.bound.insert(c.name.to_string());
                }
                Stmt::Import(imp) => {
                    for alias in &imp.names {
                        if alias.name.as_str() != "*" {
                            let local = alias
                                .asname
                                .as_deref()
                                .unwrap_or_else(|| alias.name.split('.').next().unwrap_or(""));
                            self.bound.insert(local.to_string());
                        }
                    }
                }
                Stmt::ImportFrom(imp) => {
                    for alias in &imp.names {
                        if alias.name.as_str() != "*" {
                            let local = alias
                                .asname
                                .as_deref()
                                .unwrap_or_else(|| alias.name.split('.').next().unwrap_or(""));
                            self.bound.insert(local.to_string());
                        }
                    }
                }
                Stmt::Global(g) => {
                    for name in &g.names {
                        self.released.insert(name.to_string());
                    }
                }
                Stmt::Nonlocal(n) => {
                    for name in &n.names {
                        self.released.insert(name.to_string());
                    }
                }
                _ => {}
            }
            walk_stmt(self, stmt);
        }
    }

    let mut collector = BoundCollector {
        func_start: func.range.start(),
        bound: HashSet::new(),
        released: HashSet::new(),
    };
    collector.visit_parameters(&func.parameters);
    collector.visit_body(&func.body);
    for name in collector.released {
        collector.bound.remove(&name);
    }
    collector.bound
}

struct Converter<'a> {
    file: &'a PythonFile,
    module_scope: &'a HashMap<String, String>,
    bound: HashSet<String>,
}

impl<'a> Converter<'a> {
    fn span_lines(&self, range: TextRange) -> (usize, usize) {
        let start = self.file.lines.line(range.start().to_usize());
        let end = self.file.lines.end_line(&self.file.text, range);
        (start, end.max(start))
    }

    fn stmt_lines(&self, stmt: &Stmt) -> (usize, usize) {
        let start = super::structure::stmt_lineno(self.file, stmt);
        let end = self.file.lines.end_line(&self.file.text, stmt.range());
        (start, end.max(start))
    }

    fn source(&self, range: TextRange) -> &str {
        self.file
            .text
            .get(range.start().to_usize()..range.end().to_usize())
            .unwrap_or("")
    }

    fn located(
        &self,
        kind: &str,
        (start, end): (usize, usize),
        children: Vec<Value>,
        extra: &[(&str, Value)],
    ) -> Value {
        let mut map = Map::new();
        map.insert("kind".into(), Value::String(kind.into()));
        map.insert("children".into(), Value::Array(children));
        for (k, v) in extra {
            map.insert((*k).into(), v.clone());
        }
        map.insert("start".into(), json!(start));
        map.insert("end".into(), json!(end));
        Value::Object(map)
    }

    fn with_snippet(&self, mut node: Value, range: TextRange) -> Value {
        if let Value::Object(ref mut map) = node {
            let is_snippet = map
                .get("kind")
                .and_then(Value::as_str)
                .is_some_and(|k| SNIPPET_KINDS.contains(&k));
            if is_snippet && !map.contains_key("text") {
                let seg = self.source(range);
                if !seg.is_empty() {
                    map.insert("text".into(), Value::String(shortened(seg)));
                }
            }
        }
        node
    }

    fn name_node(&self, text: &str, lines: (usize, usize)) -> Value {
        if self.bound.contains(text) {
            self.located(
                "name",
                lines,
                Vec::new(),
                &[("binding", json!("bound")), ("value", json!(text)), ("text", json!(text))],
            )
        } else {
            let value = self.module_scope.get(text).map(String::as_str).unwrap_or(text);
            self.located(
                "name",
                lines,
                Vec::new(),
                &[("binding", json!("free")), ("value", json!(value)), ("text", json!(text))],
            )
        }
    }

    fn type_of(&self, expr: Option<&Expr>) -> Value {
        let Some(expr) = expr else { return none_node() };
        let seg = strip_ws(self.source(expr.range()));
        self.located("type", self.span_lines(expr.range()), Vec::new(), &[("value", json!(seg))])
    }

    fn parameters(&self, params: Option<&Parameters>, owner_lines: (usize, usize)) -> Value {
        let mut items = Vec::new();
        if let Some(params) = params {
            for p in params.posonlyargs.iter().chain(&params.args) {
                items.push(self.parameter(&p.parameter, p.default.as_deref(), None));
            }
            if let Some(v) = &params.vararg {
                items.push(self.parameter(v, None, Some("rest")));
            }
            for p in &params.kwonlyargs {
                items.push(self.parameter(&p.parameter, p.default.as_deref(), Some("keyword")));
            }
            if let Some(k) = &params.kwarg {
                items.push(self.parameter(k, None, Some("keywords")));
            }
        }
        self.located("parameters", owner_lines, items, &[])
    }

    fn parameter(&self, param: &Parameter, default: Option<&Expr>, form: Option<&str>) -> Value {
        let lines = self.span_lines(param.range);
        let mut name = self.name_node(param.name.as_str(), lines);
        if let Some(form) = form {
            name = self.located("expression", lines, vec![name], &[("value", json!(form))]);
        }
        if let Some(default) = default {
            name = self.located(
                "expression",
                lines,
                vec![name, self.expr(default)],
                &[("value", json!("default"))],
            );
        }
        self.located("parameter", lines, vec![self.type_of(param.annotation.as_deref()), name], &[])
    }

    fn block(&self, stmts: &[Stmt], fallback_lines: (usize, usize)) -> Value {
        let lines = stmts.first().map_or(fallback_lines, |s| self.stmt_lines(s));
        let children = stmts.iter().map(|s| self.statement(s)).collect();
        self.located("block", lines, children, &[])
    }

    fn statement(&self, stmt: &Stmt) -> Value {
        let node = self.stmt(stmt);
        let is_stmt = node
            .get("kind")
            .and_then(Value::as_str)
            .is_some_and(|k| STATEMENT_KINDS.contains(&k));
        if is_stmt {
            node
        } else {
            self.located("evaluate", self.stmt_lines(stmt), vec![node], &[])
        }
    }

    fn opaque_stmt(&self, kind_name: &str, stmt: &Stmt) -> Value {
        let seg = self.source(stmt.range());
        let text = if seg.is_empty() { kind_name.to_string() } else { flat(seg) };
        self.located(
            "statement",
            self.stmt_lines(stmt),
            Vec::new(),
            &[("value", json!(format!("{kind_name}:{text}")))],
        )
    }

    fn stmt(&self, stmt: &Stmt) -> Value {
        let lines = self.stmt_lines(stmt);
        match stmt {
            Stmt::Expr(e) => self.located("evaluate", lines, vec![self.expr(&e.value)], &[]),
            Stmt::Assign(a) => {
                let mut node = self.expr(&a.value);
                for target in a.targets.iter().rev() {
                    node = self.located("assign", lines, vec![self.expr(target), node], &[("value", json!("="))]);
                }
                self.located("evaluate", lines, vec![node], &[])
            }
            Stmt::AugAssign(a) => {
                let value = format!("{}=", op_str(a.op));
                let assign = self.located(
                    "assign",
                    lines,
                    vec![self.expr(&a.target), self.expr(&a.value)],
                    &[("value", json!(value))],
                );
                self.located("evaluate", lines, vec![assign], &[])
            }
            Stmt::AnnAssign(a) => {
                let val = a.value.as_deref().map_or_else(none_node, |v| self.expr(v));
                self.located("declare", lines, vec![self.type_of(Some(&a.annotation)), self.expr(&a.target), val], &[])
            }
            Stmt::If(i) => self.if_chain(&i.test, &i.body, &i.elif_else_clauses, lines),
            Stmt::For(f) => {
                let loop_node = self.located(
                    "foreach",
                    lines,
                    vec![none_node(), self.expr(&f.target), self.expr(&f.iter), self.block(&f.body, lines)],
                    &[],
                );
                if f.orelse.is_empty() {
                    loop_node
                } else {
                    self.located("statement", lines, vec![loop_node, self.block(&f.orelse, lines)], &[("value", json!("for-else"))])
                }
            }
            Stmt::While(w) => {
                let loop_node = self.located("while", lines, vec![self.expr(&w.test), self.block(&w.body, lines)], &[]);
                if w.orelse.is_empty() {
                    loop_node
                } else {
                    self.located("statement", lines, vec![loop_node, self.block(&w.orelse, lines)], &[("value", json!("while-else"))])
                }
            }
            Stmt::Return(r) => {
                let val = r.value.as_deref().map_or_else(none_node, |v| self.expr(v));
                self.located("return", lines, vec![val], &[])
            }
            Stmt::Raise(r) => {
                let mut err = r.exc.as_deref().map_or_else(none_node, |e| self.expr(e));
                if let Some(cause) = &r.cause {
                    err = self.located("expression", lines, vec![err, self.expr(cause)], &[("value", json!("cause"))]);
                }
                self.located("throw", lines, vec![err], &[])
            }
            Stmt::Break(_) => self.located("break", lines, Vec::new(), &[]),
            Stmt::Continue(_) => self.located("continue", lines, Vec::new(), &[]),
            Stmt::Pass(_) => self.located("statement", lines, Vec::new(), &[("value", json!("pass"))]),
            Stmt::Try(t) => {
                let mut parts = vec![self.block(&t.body, lines)];
                for ExceptHandler::ExceptHandler(h) in &t.handlers {
                    let h_lines = self.span_lines(h.range);
                    let ty = h.type_.as_deref().map_or_else(none_node, |e| self.expr(e));
                    let name = h.name.as_ref().map_or_else(none_node, |n| self.name_node(n.as_str(), h_lines));
                    parts.push(self.located(
                        "statement",
                        h_lines,
                        vec![ty, name, self.block(&h.body, h_lines)],
                        &[("value", json!("catch"))],
                    ));
                }
                if !t.orelse.is_empty() {
                    parts.push(self.located("statement", lines, vec![self.block(&t.orelse, lines)], &[("value", json!("else"))]));
                }
                if !t.finalbody.is_empty() {
                    parts.push(self.located("statement", lines, vec![self.block(&t.finalbody, lines)], &[("value", json!("finally"))]));
                }
                self.located("statement", lines, parts, &[("value", json!("try"))])
            }
            Stmt::With(w) => {
                let mut parts: Vec<Value> = w
                    .items
                    .iter()
                    .map(|item| {
                        let ilines = self.span_lines(item.context_expr.range());
                        let opt = item.optional_vars.as_deref().map_or_else(none_node, |e| self.expr(e));
                        self.located("statement", ilines, vec![self.expr(&item.context_expr), opt], &[("value", json!("item"))])
                    })
                    .collect();
                parts.push(self.block(&w.body, lines));
                self.located("statement", lines, parts, &[("value", json!("with"))])
            }
            Stmt::Match(m) => {
                if m.cases.iter().any(|c| pattern_has_capture(&c.pattern)) {
                    return self.opaque_stmt("Match", stmt);
                }
                let mut parts = vec![self.expr(&m.subject)];
                for case in &m.cases {
                    parts.push(self.match_case(case));
                }
                self.located("statement", lines, parts, &[("value", json!("match"))])
            }
            Stmt::Assert(a) => {
                let msg = a.msg.as_deref().map_or_else(none_node, |e| self.expr(e));
                self.located("statement", lines, vec![self.expr(&a.test), msg], &[("value", json!("assert"))])
            }
            Stmt::Delete(d) => {
                let targets = d.targets.iter().map(|t| self.expr(t)).collect();
                self.located("statement", lines, targets, &[("value", json!("delete"))])
            }
            Stmt::Global(g) => {
                let names: Vec<&str> = g.names.iter().map(|n| n.as_str()).collect();
                self.located("statement", lines, Vec::new(), &[("value", json!(format!("global {}", names.join(","))))])
            }
            Stmt::Nonlocal(n) => {
                let names: Vec<&str> = n.names.iter().map(|x| x.as_str()).collect();
                self.located("statement", lines, Vec::new(), &[("value", json!(format!("nonlocal {}", names.join(","))))])
            }
            Stmt::FunctionDef(f) => {
                let flines = self.stmt_lines(stmt);
                let lam = self.located(
                    "lambda",
                    flines,
                    vec![self.parameters(Some(&f.parameters), flines), self.block(&f.body, flines)],
                    &[],
                );
                self.located("declare", flines, vec![none_node(), self.name_node(f.name.as_str(), flines), lam], &[])
            }
            Stmt::ClassDef(_) => self.opaque_stmt("ClassDef", stmt),
            Stmt::Import(_) => self.opaque_stmt("Import", stmt),
            Stmt::ImportFrom(_) => self.opaque_stmt("ImportFrom", stmt),
            Stmt::TypeAlias(_) => self.opaque_stmt("TypeAlias", stmt),
            Stmt::IpyEscapeCommand(_) => self.opaque_stmt("IpyEscapeCommand", stmt),
        }
    }

    fn if_chain(&self, test: &Expr, body: &[Stmt], rest: &[ElifElseClause], lines: (usize, usize)) -> Value {
        let alternative = match rest.split_first() {
            None => none_node(),
            Some((first, tail)) => match &first.test {
                Some(elif_test) => {
                    let elif_start = self.file.lines.line(first.range.start().to_usize());
                    let elif_lines = (elif_start, lines.1);
                    let nested = self.if_chain(elif_test, &first.body, tail, elif_lines);
                    self.located("block", elif_lines, vec![nested], &[])
                }
                None => self.block(&first.body, lines),
            },
        };
        self.located("if", lines, vec![self.expr(test), self.block(body, lines), alternative], &[])
    }

    fn match_case(&self, case: &MatchCase) -> Value {
        let plines = self.span_lines(case.pattern.range());
        let mut labels = self.pattern_labels(&case.pattern);
        if let Some(guard) = &case.guard {
            let glines = self.span_lines(guard.range());
            let gseg = flat(self.source(guard.range()));
            labels.push(self.located("expression", glines, Vec::new(), &[("value", json!(format!("guard:{gseg}")))]));
        }
        let label = self.located("statement", plines, labels, &[("value", json!("label"))]);
        self.located("statement", plines, vec![label, self.block(&case.body, plines)], &[("value", json!("rule"))])
    }

    fn pattern_labels(&self, pattern: &Pattern) -> Vec<Value> {
        let lines = self.span_lines(pattern.range());
        match pattern {
            Pattern::MatchValue(v) => vec![self.expr(&v.value)],
            Pattern::MatchSingleton(s) => {
                let (lit, val) = match s.value {
                    Singleton::True => ("boolean", "true"),
                    Singleton::False => ("boolean", "false"),
                    Singleton::None => ("null", "null"),
                };
                vec![self.located("literal", lines, Vec::new(), &[("literal", json!(lit)), ("value", json!(val))])]
            }
            Pattern::MatchOr(o) => {
                let parts: Vec<Vec<Value>> = o.patterns.iter().map(|p| self.pattern_labels(p)).collect();
                let simple = parts.iter().all(|part| {
                    part.len() == 1
                        && part[0]
                            .get("kind")
                            .and_then(Value::as_str)
                            .is_some_and(|k| matches!(k, "literal" | "member" | "unary"))
                });
                if simple {
                    return parts.into_iter().map(|mut p| p.remove(0)).collect();
                }
                let seg = flat(self.source(pattern.range()));
                vec![self.located("expression", lines, Vec::new(), &[("value", json!(format!("pattern:{seg}")))])]
            }
            Pattern::MatchAs(a) if a.pattern.is_none() && a.name.is_none() => Vec::new(),
            _ => {
                let seg = flat(self.source(pattern.range()));
                vec![self.located("expression", lines, Vec::new(), &[("value", json!(format!("pattern:{seg}")))])]
            }
        }
    }

    fn keyword_node(&self, kw: &Keyword) -> Value {
        let value = kw.arg.as_ref().map_or_else(|| "spread-keywords".to_string(), |a| format!("argument:{a}"));
        self.located("expression", self.span_lines(kw.range), vec![self.expr(&kw.value)], &[("value", json!(value))])
    }

    fn generator_node(&self, comp: &Comprehension) -> Value {
        let mut parts = vec![self.expr(&comp.target), self.expr(&comp.iter)];
        parts.extend(comp.ifs.iter().map(|cond| self.expr(cond)));
        self.located("expression", self.span_lines(comp.iter.range()), parts, &[("value", json!("generator"))])
    }

    fn chained(&self, mut nodes: Vec<Value>, op: &str, lines: (usize, usize)) -> Value {
        let mut iter = nodes.drain(..);
        let mut current = iter.next().unwrap_or_else(none_node);
        for part in iter {
            current = self.located("binary", lines, vec![current, part], &[("value", json!(op))]);
        }
        current
    }

    fn expr(&self, expr: &Expr) -> Value {
        let range = expr.range();
        let lines = self.span_lines(range);
        let node = match expr {
            Expr::Name(n) => self.name_node(n.id.as_str(), lines),
            Expr::BooleanLiteral(b) => self.located(
                "literal",
                lines,
                Vec::new(),
                &[("literal", json!("boolean")), ("value", json!(if b.value { "true" } else { "false" }))],
            ),
            Expr::NoneLiteral(_) => {
                self.located("literal", lines, Vec::new(), &[("literal", json!("null")), ("value", json!("null"))])
            }
            Expr::EllipsisLiteral(_) => {
                self.located("literal", lines, Vec::new(), &[("literal", json!("ellipsis")), ("value", json!("..."))])
            }
            Expr::NumberLiteral(n) => {
                let repr = match &n.value {
                    Number::Int(i) => i.to_string(),
                    Number::Float(f) => python_float_repr(*f),
                    Number::Complex { real, imag } => {
                        if *real == 0.0 {
                            format!("{}j", super::facts::python_complex_part_repr(*imag))
                        } else {
                            format!(
                                "({}+{}j)",
                                super::facts::python_complex_part_repr(*real),
                                super::facts::python_complex_part_repr(*imag),
                            )
                        }
                    }
                };
                self.located("literal", lines, Vec::new(), &[("literal", json!("number")), ("value", json!(repr))])
            }
            Expr::StringLiteral(s) => self.located(
                "literal",
                lines,
                Vec::new(),
                &[("literal", json!("string")), ("value", json!(python_str_repr(s.value.to_str())))],
            ),
            Expr::BytesLiteral(b) => {
                let bytes: Vec<u8> = b.value.bytes().collect();
                self.located(
                    "literal",
                    lines,
                    Vec::new(),
                    &[("literal", json!("bytes")), ("value", json!(python_bytes_repr(&bytes)))],
                )
            }
            Expr::Attribute(a) => {
                self.located("member", lines, vec![self.expr(&a.value)], &[("value", json!(a.attr.as_str()))])
            }
            Expr::Call(c) => {
                let mut children = vec![self.expr(&c.func)];
                if c.arguments.args.len() == 1 && c.arguments.keywords.is_empty() {
                    if let Expr::Generator(g) = &c.arguments.args[0] {
                        if !g.parenthesized {
                            children.push(self.generator_expr(g, c.arguments.range));
                            return self.with_snippet(self.located("call", lines, children, &[]), range);
                        }
                    }
                }
                children.extend(c.arguments.args.iter().map(|a| self.expr(a)));
                children.extend(c.arguments.keywords.iter().map(|k| self.keyword_node(k)));
                self.located("call", lines, children, &[])
            }
            Expr::Subscript(s) => self.located("index", lines, vec![self.expr(&s.value), self.expr(&s.slice)], &[]),
            Expr::Slice(s) => {
                let parts = vec![
                    s.lower.as_deref().map_or_else(none_node, |e| self.expr(e)),
                    s.upper.as_deref().map_or_else(none_node, |e| self.expr(e)),
                    s.step.as_deref().map_or_else(none_node, |e| self.expr(e)),
                ];
                self.located("expression", lines, parts, &[("value", json!("slice"))])
            }
            Expr::BinOp(b) => self.located(
                "binary",
                lines,
                vec![self.expr(&b.left), self.expr(&b.right)],
                &[("value", json!(op_str(b.op)))],
            ),
            Expr::BoolOp(b) => {
                let values = b.values.iter().map(|v| self.expr(v)).collect();
                self.chained(values, bool_op_str(b.op), lines)
            }
            Expr::Compare(c) => {
                let converted: Vec<Value> = c.operands.iter().map(|o| self.expr(o)).collect();
                let mut parts = Vec::with_capacity(c.ops.len());
                for (index, &op) in c.ops.iter().enumerate() {
                    let children = vec![converted[index].clone(), converted[index + 1].clone()];
                    if c.ops.len() == 1 {
                        parts.push(self.located("binary", lines, children, &[("value", json!(cmp_op_str(op)))]));
                    } else {
                        let span_start = c.operands[index].range().start();
                        let span_end = c.operands[index + 1].range().end();
                        let seg = shortened(self.source(TextRange::new(span_start, span_end)));
                        parts.push(self.located(
                            "binary",
                            lines,
                            children,
                            &[("value", json!(cmp_op_str(op))), ("text", json!(seg))],
                        ));
                    }
                }
                self.chained(parts, "&&", lines)
            }
            Expr::UnaryOp(u) => {
                self.located("unary", lines, vec![self.expr(&u.operand)], &[("value", json!(unary_op_str(u.op)))])
            }
            Expr::If(i) => {
                self.located("conditional", lines, vec![self.expr(&i.test), self.expr(&i.body), self.expr(&i.orelse)], &[])
            }
            Expr::Lambda(l) => {
                self.located("lambda", lines, vec![self.parameters(l.parameters.as_deref(), lines), self.expr(&l.body)], &[])
            }
            Expr::Named(n) => {
                self.located("assign", lines, vec![self.expr(&n.target), self.expr(&n.value)], &[("value", json!(":="))])
            }
            Expr::List(l) => {
                self.located("expression", lines, l.elts.iter().map(|e| self.expr(e)).collect(), &[("value", json!("list"))])
            }
            Expr::Tuple(t) => {
                self.located("expression", lines, t.elts.iter().map(|e| self.expr(e)).collect(), &[("value", json!("tuple"))])
            }
            Expr::Set(s) => {
                self.located("expression", lines, s.elts.iter().map(|e| self.expr(e)).collect(), &[("value", json!("set"))])
            }
            Expr::Dict(d) => {
                let pairs = d
                    .items
                    .iter()
                    .map(|item| {
                        let k = item.key.as_ref().map_or_else(none_node, |e| self.expr(e));
                        let v = self.expr(&item.value);
                        self.located("expression", self.span_lines(item.value.range()), vec![k, v], &[("value", json!("entry"))])
                    })
                    .collect();
                self.located("expression", lines, pairs, &[("value", json!("dict"))])
            }
            Expr::ListComp(c) => {
                let mut parts = vec![self.expr(&c.elt)];
                parts.extend(c.generators.iter().map(|g| self.generator_node(g)));
                self.located("expression", lines, parts, &[("value", json!("list-comprehension"))])
            }
            Expr::SetComp(c) => {
                let mut parts = vec![self.expr(&c.elt)];
                parts.extend(c.generators.iter().map(|g| self.generator_node(g)));
                self.located("expression", lines, parts, &[("value", json!("set-comprehension"))])
            }
            Expr::Generator(c) => self.generator_expr(c, c.range),
            Expr::DictComp(c) => {
                let mut parts = vec![
                    c.key.as_deref().map_or_else(none_node, |e| self.expr(e)),
                    self.expr(&c.value),
                ];
                parts.extend(c.generators.iter().map(|g| self.generator_node(g)));
                self.located("expression", lines, parts, &[("value", json!("dict-comprehension"))])
            }
            Expr::FString(f) => {
                let mut parts: Vec<Value> = Vec::new();
                let mut pending_lit: Option<(String, TextRange)> = None;
                let flush_lit = |pending: &mut Option<(String, TextRange)>, out: &mut Vec<Value>| {
                    if let Some((text, span)) = pending.take() {
                        if !text.is_empty() {
                            out.push(self.located(
                                "literal",
                                self.span_lines(span),
                                Vec::new(),
                                &[("literal", json!("string")), ("value", json!(python_str_repr(&text)))],
                            ));
                        }
                    }
                };
                let push_lit = |pending: &mut Option<(String, TextRange)>, piece: &str, span: TextRange| {
                    match pending {
                        Some((buf, cur)) => {
                            buf.push_str(piece);
                            *cur = TextRange::new(cur.start(), span.end());
                        }
                        None => *pending = Some((piece.to_string(), span)),
                    }
                };
                for part in f.value.iter() {
                    match part {
                        FStringPartRef::Literal(lit) => push_lit(&mut pending_lit, &lit.value, lit.range),
                        FStringPartRef::FString(fs) => {
                            for elem in fs.elements.iter() {
                                match elem {
                                    InterpolatedStringElement::Literal(lit) => {
                                        push_lit(&mut pending_lit, &lit.value, lit.range);
                                    }
                                    InterpolatedStringElement::Interpolation(interp) => {
                                        if let Some(debug) = &interp.debug_text {
                                            let mut text = String::new();
                                            text.push_str(debug.leading());
                                            text.push_str(self.source(interp.expression.range()));
                                            text.push_str(debug.trailing());
                                            push_lit(&mut pending_lit, &text, interp.range);
                                        }
                                        flush_lit(&mut pending_lit, &mut parts);
                                        let ilines = self.span_lines(interp.range);
                                        let spec = interp.format_spec.as_deref().map_or_else(none_node, |spec| {
                                            let spec_start = spec.range.start().to_usize();
                                            let spec_range = if spec_start > 0
                                                && self.file.text.as_bytes().get(spec_start - 1) == Some(&b':')
                                            {
                                                TextRange::new(
                                                    ruff_text_size::TextSize::new((spec_start - 1) as u32),
                                                    spec.range.end(),
                                                )
                                            } else {
                                                spec.range
                                            };
                                            let slines = self.span_lines(spec_range);
                                            let spec_parts = spec
                                                .elements
                                                .iter()
                                                .map(|el| match el {
                                                    InterpolatedStringElement::Literal(l) => self.located(
                                                        "literal",
                                                        self.span_lines(l.range),
                                                        Vec::new(),
                                                        &[("literal", json!("string")), ("value", json!(python_str_repr(&l.value)))],
                                                    ),
                                                    InterpolatedStringElement::Interpolation(inner) => {
                                                        let val = self.expr(&inner.expression);
                                                        self.with_snippet(
                                                            self.located("expression", self.span_lines(inner.range), vec![val, none_node()], &[("value", json!("format"))]),
                                                            inner.range,
                                                        )
                                                    }
                                                })
                                                .collect();
                                            self.with_snippet(
                                                self.located("expression", slines, spec_parts, &[("value", json!("template"))]),
                                                spec_range,
                                            )
                                        });
                                        parts.push(self.with_snippet(
                                            self.located(
                                                "expression",
                                                ilines,
                                                vec![self.expr(&interp.expression), spec],
                                                &[("value", json!("format"))],
                                            ),
                                            interp.range,
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
                flush_lit(&mut pending_lit, &mut parts);
                self.located("expression", lines, parts, &[("value", json!("template"))])
            }
            Expr::Await(a) => self.located("expression", lines, vec![self.expr(&a.value)], &[("value", json!("await"))]),
            Expr::Yield(y) => {
                let v = y.value.as_deref().map_or_else(none_node, |e| self.expr(e));
                self.located("expression", lines, vec![v], &[("value", json!("yield"))])
            }
            Expr::YieldFrom(y) => {
                self.located("expression", lines, vec![self.expr(&y.value)], &[("value", json!("yield-from"))])
            }
            Expr::Starred(s) => self.located("expression", lines, vec![self.expr(&s.value)], &[("value", json!("spread"))]),
            Expr::TString(_) | Expr::IpyEscapeCommand(_) => {
                let seg = flat(self.source(range));
                self.located("expression", lines, Vec::new(), &[("value", json!(format!("Expr:{seg}")))])
            }
        };
        self.with_snippet(node, range)
    }

    fn generator_expr(&self, c: &ruff_python_ast::ExprGenerator, span: TextRange) -> Value {
        let lines = self.span_lines(span);
        let mut parts = vec![self.expr(&c.elt)];
        parts.extend(c.generators.iter().map(|g| self.generator_node(g)));
        self.with_snippet(self.located("expression", lines, parts, &[("value", json!("generator"))]), span)
    }

    fn convert_function(&self, func: &StmtFunctionDef) -> Value {
        let start = super::structure::definition_line(
            self.file,
            &func.decorator_list,
            func.range.start().to_usize(),
            func.name.range.start().to_usize(),
        );
        let end = self.file.lines.end_line(&self.file.text, func.range).max(start);
        let lines = (start, end);
        self.located(
            "function",
            lines,
            vec![
                self.type_of(func.returns.as_deref()),
                self.parameters(Some(&func.parameters), lines),
                self.block(&func.body, lines),
            ],
            &[],
        )
    }
}

fn pattern_has_capture(pattern: &Pattern) -> bool {
    struct CaptureCheck {
        found: bool,
    }
    impl<'a> Visitor<'a> for CaptureCheck {
        fn visit_pattern(&mut self, pattern: &'a Pattern) {
            if self.found {
                return;
            }
            match pattern {
                Pattern::MatchAs(a) if a.name.is_some() => self.found = true,
                Pattern::MatchStar(s) if s.name.is_some() => self.found = true,
                Pattern::MatchMapping(m)
                    if m.items.iter().any(|item| matches!(item, MappingPatternItem::Rest(_))) =>
                {
                    self.found = true
                }
                _ => walk_pattern(self, pattern),
            }
        }
    }
    let mut check = CaptureCheck { found: false };
    check.visit_pattern(pattern);
    check.found
}

fn module_names(stmt: &Stmt) -> Vec<String> {
    match stmt {
        Stmt::FunctionDef(f) => vec![f.name.to_string()],
        Stmt::ClassDef(c) => vec![c.name.to_string()],
        Stmt::Assign(a) => a
            .targets
            .iter()
            .filter_map(|t| match t {
                Expr::Name(n) => Some(n.id.to_string()),
                _ => None,
            })
            .collect(),
        Stmt::AnnAssign(a) => match a.target.as_ref() {
            Expr::Name(n) => vec![n.id.to_string()],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn module_scope(
    module: &ModModule,
    bindings: &HashMap<String, ImportBinding>,
    module_name: &str,
) -> HashMap<String, String> {
    let mut names = HashMap::new();
    for stmt in &module.body {
        for name in module_names(stmt) {
            names.insert(name.clone(), format!("{module_name}#{name}"));
        }
    }
    for (local, binding) in bindings {
        let dots = ".".repeat(binding.level as usize);
        let source = format!("{dots}{}", binding.module.as_deref().unwrap_or(""));
        let target = match &binding.name {
            Some(imported) => format!("{source}#{imported}"),
            None => source,
        };
        names.insert(local.clone(), target);
    }
    names
}

fn module_of(relative: &str) -> String {
    let stem = relative.strip_suffix(".py").unwrap_or(relative);
    let dotted = stem.replace('/', ".");
    dotted.strip_suffix(".__init__").unwrap_or(&dotted).to_string()
}

fn unit_roots<'a>(file: &PythonFile, module: &'a ModModule) -> Vec<(&'a StmtFunctionDef, String)> {
    let mut roots = Vec::new();
    let mut pending: Vec<(&'a Stmt, String)> = module.body.iter().map(|s| (s, String::new())).collect();
    let mut idx = 0;
    while idx < pending.len() {
        let (stmt, qualifier) = pending[idx].clone();
        idx += 1;
        match stmt {
            Stmt::FunctionDef(f) => roots.push((f, format!("{qualifier}{}", f.name))),
            Stmt::ClassDef(c) => {
                let next_q = format!("{qualifier}{}.", c.name);
                for child in &c.body {
                    pending.push((child, next_q.clone()));
                }
            }
            _ => {}
        }
    }
    roots.sort_by_key(|(f, _)| {
        let line = super::structure::definition_line(
            file,
            &f.decorator_list,
            f.range.start().to_usize(),
            f.name.range.start().to_usize(),
        );
        let col = file.lines.col_offset(f.range.start().to_usize());
        (line, col)
    });
    roots
}

fn fstring_middle_token_count(raw: &str) -> usize {
    let bytes = raw.as_bytes();
    let mut chunk_start = 0;
    let mut idx = 0;
    let mut count = 0;
    while idx + 1 < bytes.len() {
        if (bytes[idx] == b'{' && bytes[idx + 1] == b'{') || (bytes[idx] == b'}' && bytes[idx + 1] == b'}') {
            count += 1;
            idx += 2;
            chunk_start = idx;
        } else {
            idx += 1;
        }
    }
    if chunk_start < raw.len() {
        count += 1;
    }
    count
}

fn token_count(file: &PythonFile, func: &StmtFunctionDef) -> usize {
    let first_line = file.lines.line(func.range.start().to_usize());
    let last_line = file.lines.end_line(&file.text, func.range);
    let (start_byte, end_byte) = file.lines.line_range_bytes(&file.text, first_line, last_line);
    file.parsed
        .tokens()
        .iter()
        .filter(|tok| {
            let s = tok.start().to_usize();
            s >= start_byte
                && s < end_byte
                && !matches!(
                    tok.kind(),
                    TokenKind::Comment
                        | TokenKind::Newline
                        | TokenKind::NonLogicalNewline
                        | TokenKind::Indent
                        | TokenKind::Dedent
                        | TokenKind::EndOfFile
                )
        })
        .map(|tok| {
            if tok.kind() == TokenKind::FStringMiddle {
                let raw = &file.text[tok.range().start().to_usize()..tok.range().end().to_usize()];
                fstring_middle_token_count(raw)
            } else {
                1
            }
        })
        .sum()
}

pub fn near_duplicate_units(
    file: &PythonFile,
    bindings: &HashMap<String, ImportBinding>,
    relative: &str,
) -> Vec<NearDuplicateUnit> {
    let module = file.parsed.syntax();
    let scope = module_scope(module, bindings, &module_of(relative));
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut units = Vec::new();
    for (func, label) in unit_roots(file, module) {
        let count = seen.entry(label.clone()).and_modify(|c| *c += 1).or_insert(1);
        let name = if *count == 1 { label.clone() } else { format!("{label}#{count}") };
        let converter = Converter { file, module_scope: &scope, bound: bound_names(func) };
        let tree = converter.convert_function(func);
        let start = tree.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
        let end = tree.get("end").and_then(Value::as_u64).unwrap_or(0) as usize;
        units.push(NearDuplicateUnit {
            name,
            start,
            end,
            tokens: token_count(file, func),
            is_final: !label.contains('.'),
            tree,
        });
    }
    units
}
