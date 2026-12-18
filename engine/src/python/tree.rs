//! The Python rule tree: every node of `ruff_python_ast::ModModule` in a flat arena with its kind,
//! field name, operator/keyword marks, byte span, parent, children and last descendant.
use super::{LineIndex, PythonFile};
use ruff_python_ast::{
    Alias, Arguments, BoolOp, CmpOp, Comprehension, Decorator, ElifElseClause, ExceptHandler, Expr,
    FStringPartRef, InterpolatedStringElement, Keyword, MappingPatternItem, MatchCase, ModModule,
    Operator, Parameter, ParameterWithDefault, Parameters, Pattern, PatternOrKeyword, Stmt,
    TypeParam, UnaryOp, WithItem,
};
use ruff_text_size::{Ranged, TextRange};

pub const ROOT: u32 = u32::MAX;

pub struct Node {
    pub kind: &'static str,
    pub field: Option<&'static str>,
    pub marks: String,
    pub start: usize,
    pub end: usize,
    pub parent: u32,
    pub children: Vec<u32>,
}

pub struct PythonTree {
    pub nodes: Vec<Node>,
    pub last: Vec<u32>,
    lines: LineIndex,
}

/// Every node kind in `PythonTree` and the field names it may hold.
pub const KINDS: &[(&str, &[&str])] = &[
    ("Module", &["body"]),
    ("FunctionDef", &["decorators", "name", "type_params", "parameters", "returns", "body"]),
    ("ClassDef", &["decorators", "name", "type_params", "arguments", "body"]),
    ("Return", &["value"]),
    ("Delete", &["targets"]),
    ("TypeAlias", &["name", "type_params", "value"]),
    ("Assign", &["targets", "value"]),
    ("AugAssign", &["target", "value"]),
    ("AnnAssign", &["target", "annotation", "value"]),
    ("For", &["target", "iter", "body", "orelse"]),
    ("While", &["test", "body", "orelse"]),
    ("If", &["test", "body", "elif_else_clauses"]),
    ("ElifElseClause", &["test", "body"]),
    ("With", &["items", "body"]),
    ("WithItem", &["context_expr", "optional_vars"]),
    ("Match", &["subject", "cases"]),
    ("MatchCase", &["pattern", "guard", "body"]),
    ("Raise", &["exc", "cause"]),
    ("Try", &["body", "handlers", "orelse", "finalbody"]),
    ("ExceptHandler", &["type", "name", "body"]),
    ("Assert", &["test", "msg"]),
    ("Import", &["names"]),
    ("ImportFrom", &["module", "names"]),
    ("Alias", &["name", "asname"]),
    ("Global", &["names"]),
    ("Nonlocal", &["names"]),
    ("ExprStmt", &["value"]),
    ("Pass", &[]),
    ("Break", &[]),
    ("Continue", &[]),
    ("Decorator", &["expression"]),
    ("Parameters", &["posonlyargs", "args", "vararg", "kwonlyargs", "kwarg"]),
    ("Parameter", &["name", "annotation", "default"]),
    ("Arguments", &["args", "keywords"]),
    ("Keyword", &["arg", "value"]),
    ("TypeParams", &["type_params"]),
    ("TypeParam", &["name", "bound", "default"]),
    ("Comprehension", &["target", "iter", "ifs"]),
    ("BoolOp", &["values"]),
    ("Named", &["target", "value"]),
    ("BinOp", &["left", "right"]),
    ("UnaryOp", &["operand"]),
    ("Lambda", &["parameters", "body"]),
    ("IfExp", &["test", "body", "orelse"]),
    ("Dict", &["items"]),
    ("DictItem", &["key", "value"]),
    ("Set", &["elts"]),
    ("ListComp", &["elt", "generators"]),
    ("SetComp", &["elt", "generators"]),
    ("DictComp", &["key", "value", "generators"]),
    ("Generator", &["elt", "generators"]),
    ("Await", &["value"]),
    ("Yield", &["value"]),
    ("YieldFrom", &["value"]),
    ("Compare", &["operands"]),
    ("Call", &["func", "arguments"]),
    ("FString", &["parts"]),
    ("FStringLiteral", &[]),
    ("FStringInterpolation", &["expression", "format_spec"]),
    ("TString", &[]),
    ("StringLiteral", &[]),
    ("BytesLiteral", &[]),
    ("NumberLiteral", &[]),
    ("BooleanLiteral", &[]),
    ("NoneLiteral", &[]),
    ("EllipsisLiteral", &[]),
    ("Attribute", &["value", "attr"]),
    ("Subscript", &["value", "slice"]),
    ("Starred", &["value"]),
    ("Name", &[]),
    ("Identifier", &[]),
    ("List", &["elts"]),
    ("Tuple", &["elts"]),
    ("Slice", &["lower", "upper", "step"]),
    ("MatchValue", &["value"]),
    ("MatchSingleton", &[]),
    ("MatchSequence", &["patterns"]),
    ("MatchMapping", &["keys", "patterns", "rest"]),
    ("MatchClass", &["cls", "patterns", "kwd_attrs", "kwd_patterns"]),
    ("MatchStar", &["name"]),
    ("MatchAs", &["pattern", "name"]),
    ("MatchOr", &["patterns"]),
    ("Block", &["body"]),
    ("IpyEscapeCommand", &[]),
];

impl PythonTree {
    pub fn of(file: &PythonFile) -> Self {
        Self::from_module(file.parsed.syntax(), file.lines.clone())
    }

    pub fn from_module(module: &ModModule, lines: LineIndex) -> Self {
        let mut builder = Builder { nodes: Vec::new() };
        let root = builder.push("Module", None, String::new(), module.range, ROOT);
        for stmt in &module.body {
            builder.stmt(stmt, Some("body"), root);
        }
        let last = compute_last(&builder.nodes);
        Self { nodes: builder.nodes, last, lines }
    }

    pub fn source<'a>(&self, text: &'a str, id: u32) -> &'a str {
        let node = &self.nodes[id as usize];
        text.get(node.start..node.end.max(node.start)).unwrap_or_default()
    }

    pub fn place(&self, text: &str, byte: usize) -> (usize, usize) {
        self.lines.place_utf16(text, byte)
    }
}

fn compute_last(nodes: &[Node]) -> Vec<u32> {
    let mut last: Vec<u32> = (0..nodes.len() as u32).collect();
    for id in (0..nodes.len()).rev() {
        let parent = nodes[id].parent;
        if parent != ROOT {
            last[parent as usize] = last[parent as usize].max(last[id]);
        }
    }
    last
}

struct Builder {
    nodes: Vec<Node>,
}

impl Builder {
    fn push(
        &mut self,
        kind: &'static str,
        field: Option<&'static str>,
        marks: String,
        range: TextRange,
        parent: u32,
    ) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(Node {
            kind,
            field,
            marks,
            start: range.start().to_usize(),
            end: range.end().to_usize(),
            parent,
            children: Vec::new(),
        });
        if parent != ROOT {
            self.nodes[parent as usize].children.push(id);
        }
        id
    }

    fn ident(&mut self, ident: &ruff_python_ast::Identifier, field: Option<&'static str>, parent: u32) {
        self.push("Identifier", field, String::new(), ident.range, parent);
    }

    fn decorator(&mut self, dec: &Decorator, parent: u32) {
        let id = self.push("Decorator", Some("decorators"), String::new(), dec.range, parent);
        self.expr(&dec.expression, Some("expression"), id);
    }

    fn type_params(&mut self, tp: &ruff_python_ast::TypeParams, parent: u32) {
        let id = self.push("TypeParams", Some("type_params"), String::new(), tp.range, parent);
        for param in &tp.type_params {
            match param {
                TypeParam::TypeVar(tv) => {
                    let pid = self.push("TypeParam", Some("type_params"), "typevar".into(), tv.range, id);
                    self.ident(&tv.name, Some("name"), pid);
                    if let Some(b) = &tv.bound {
                        self.expr(b, Some("bound"), pid);
                    }
                    if let Some(d) = &tv.default {
                        self.expr(d, Some("default"), pid);
                    }
                }
                TypeParam::TypeVarTuple(tvt) => {
                    let pid = self.push("TypeParam", Some("type_params"), "typevartuple".into(), tvt.range, id);
                    self.ident(&tvt.name, Some("name"), pid);
                    if let Some(d) = &tvt.default {
                        self.expr(d, Some("default"), pid);
                    }
                }
                TypeParam::ParamSpec(ps) => {
                    let pid = self.push("TypeParam", Some("type_params"), "paramspec".into(), ps.range, id);
                    self.ident(&ps.name, Some("name"), pid);
                    if let Some(d) = &ps.default {
                        self.expr(d, Some("default"), pid);
                    }
                }
            }
        }
    }

    fn param_with_default(&mut self, p: &ParameterWithDefault, field: &'static str, parent: u32) {
        let id = self.push("Parameter", Some(field), String::new(), p.range, parent);
        self.ident(&p.parameter.name, Some("name"), id);
        if let Some(ann) = &p.parameter.annotation {
            self.expr(ann, Some("annotation"), id);
        }
        if let Some(def) = &p.default {
            self.expr(def, Some("default"), id);
        }
    }

    fn param(&mut self, p: &Parameter, field: &'static str, mark: &str, parent: u32) {
        let id = self.push("Parameter", Some(field), mark.into(), p.range, parent);
        self.ident(&p.name, Some("name"), id);
        if let Some(ann) = &p.annotation {
            self.expr(ann, Some("annotation"), id);
        }
    }

    fn parameters(&mut self, params: &Parameters, parent: u32) {
        let id = self.push("Parameters", Some("parameters"), String::new(), params.range, parent);
        for p in &params.posonlyargs {
            self.param_with_default(p, "posonlyargs", id);
        }
        for p in &params.args {
            self.param_with_default(p, "args", id);
        }
        if let Some(v) = &params.vararg {
            self.param(v, "vararg", "*", id);
        }
        for p in &params.kwonlyargs {
            self.param_with_default(p, "kwonlyargs", id);
        }
        if let Some(k) = &params.kwarg {
            self.param(k, "kwarg", "**", id);
        }
    }

    fn arguments(&mut self, args: &Arguments, parent: u32) {
        let id = self.push("Arguments", Some("arguments"), String::new(), args.range, parent);
        for arg in &args.args {
            self.expr(arg, Some("args"), id);
        }
        for kw in &args.keywords {
            self.keyword(kw, id);
        }
    }

    fn keyword(&mut self, kw: &Keyword, parent: u32) {
        let mark = if kw.arg.is_none() { "**" } else { "" };
        let id = self.push("Keyword", Some("keywords"), mark.into(), kw.range, parent);
        if let Some(arg) = &kw.arg {
            self.ident(arg, Some("arg"), id);
        }
        self.expr(&kw.value, Some("value"), id);
    }

    fn alias(&mut self, alias: &Alias, parent: u32) {
        let id = self.push("Alias", Some("names"), String::new(), alias.range, parent);
        self.ident(&alias.name, Some("name"), id);
        if let Some(asname) = &alias.asname {
            self.ident(asname, Some("asname"), id);
        }
    }

    fn comprehension(&mut self, comp: &Comprehension, parent: u32) {
        let mark = if comp.is_async { "async" } else { "" };
        let id = self.push("Comprehension", Some("generators"), mark.into(), comp.range, parent);
        self.expr(&comp.target, Some("target"), id);
        self.expr(&comp.iter, Some("iter"), id);
        for cond in &comp.ifs {
            self.expr(cond, Some("ifs"), id);
        }
    }

    fn block(&mut self, stmts: &[Stmt], field: &'static str, fallback: TextRange, parent: u32) {
        let range = match (stmts.first(), stmts.last()) {
            (Some(first), Some(last)) => TextRange::new(first.range().start(), last.range().end()),
            _ => fallback,
        };
        let id = self.push("Block", Some(field), String::new(), range, parent);
        for stmt in stmts {
            self.stmt(stmt, Some("body"), id);
        }
    }

    fn with_item(&mut self, item: &WithItem, parent: u32) {
        let id = self.push("WithItem", Some("items"), String::new(), item.range, parent);
        self.expr(&item.context_expr, Some("context_expr"), id);
        if let Some(vars) = &item.optional_vars {
            self.expr(vars, Some("optional_vars"), id);
        }
    }

    fn elif_else(&mut self, clause: &ElifElseClause, parent: u32) {
        let mark = if clause.test.is_some() { "elif" } else { "else" };
        let id = self.push("ElifElseClause", Some("elif_else_clauses"), mark.into(), clause.range, parent);
        if let Some(test) = &clause.test {
            self.expr(test, Some("test"), id);
        }
        self.block(&clause.body, "body", clause.range, id);
    }

    fn match_case(&mut self, case: &MatchCase, parent: u32) {
        let id = self.push("MatchCase", Some("cases"), String::new(), case.range, parent);
        self.pattern(&case.pattern, Some("pattern"), id);
        if let Some(guard) = &case.guard {
            self.expr(guard, Some("guard"), id);
        }
        self.block(&case.body, "body", case.range, id);
    }

    fn stmt(&mut self, stmt: &Stmt, field: Option<&'static str>, parent: u32) {
        match stmt {
            Stmt::FunctionDef(f) => {
                let mark = if f.is_async { "async" } else { "" };
                let id = self.push("FunctionDef", field, mark.into(), f.range, parent);
                for dec in &f.decorator_list {
                    self.decorator(dec, id);
                }
                self.ident(&f.name, Some("name"), id);
                if let Some(tp) = &f.type_params {
                    self.type_params(tp, id);
                }
                self.parameters(&f.parameters, id);
                if let Some(ret) = &f.returns {
                    self.expr(ret, Some("returns"), id);
                }
                self.block(&f.body, "body", f.range, id);
            }
            Stmt::ClassDef(c) => {
                let id = self.push("ClassDef", field, String::new(), c.range, parent);
                for dec in &c.decorator_list {
                    self.decorator(dec, id);
                }
                self.ident(&c.name, Some("name"), id);
                if let Some(tp) = &c.type_params {
                    self.type_params(tp, id);
                }
                if let Some(args) = &c.arguments {
                    self.arguments(args, id);
                }
                self.block(&c.body, "body", c.range, id);
            }
            Stmt::Return(r) => {
                let id = self.push("Return", field, String::new(), r.range, parent);
                if let Some(v) = &r.value {
                    self.expr(v, Some("value"), id);
                }
            }
            Stmt::Delete(d) => {
                let id = self.push("Delete", field, String::new(), d.range, parent);
                for t in &d.targets {
                    self.expr(t, Some("targets"), id);
                }
            }
            Stmt::TypeAlias(ta) => {
                let id = self.push("TypeAlias", field, String::new(), ta.range, parent);
                self.expr(&ta.name, Some("name"), id);
                if let Some(tp) = &ta.type_params {
                    self.type_params(tp, id);
                }
                self.expr(&ta.value, Some("value"), id);
            }
            Stmt::Assign(a) => {
                let id = self.push("Assign", field, "=".into(), a.range, parent);
                for t in &a.targets {
                    self.expr(t, Some("targets"), id);
                }
                self.expr(&a.value, Some("value"), id);
            }
            Stmt::AugAssign(a) => {
                let id = self.push("AugAssign", field, format!("{}=", op_mark(a.op)), a.range, parent);
                self.expr(&a.target, Some("target"), id);
                self.expr(&a.value, Some("value"), id);
            }
            Stmt::AnnAssign(a) => {
                let id = self.push("AnnAssign", field, String::new(), a.range, parent);
                self.expr(&a.target, Some("target"), id);
                self.expr(&a.annotation, Some("annotation"), id);
                if let Some(v) = &a.value {
                    self.expr(v, Some("value"), id);
                }
            }
            Stmt::For(f) => {
                let mark = if f.is_async { "async" } else { "" };
                let id = self.push("For", field, mark.into(), f.range, parent);
                self.expr(&f.target, Some("target"), id);
                self.expr(&f.iter, Some("iter"), id);
                self.block(&f.body, "body", f.range, id);
                if !f.orelse.is_empty() {
                    self.block(&f.orelse, "orelse", f.range, id);
                }
            }
            Stmt::While(w) => {
                let id = self.push("While", field, String::new(), w.range, parent);
                self.expr(&w.test, Some("test"), id);
                self.block(&w.body, "body", w.range, id);
                if !w.orelse.is_empty() {
                    self.block(&w.orelse, "orelse", w.range, id);
                }
            }
            Stmt::If(i) => {
                let id = self.push("If", field, String::new(), i.range, parent);
                self.expr(&i.test, Some("test"), id);
                self.block(&i.body, "body", i.range, id);
                for clause in &i.elif_else_clauses {
                    self.elif_else(clause, id);
                }
            }
            Stmt::With(w) => {
                let mark = if w.is_async { "async" } else { "" };
                let id = self.push("With", field, mark.into(), w.range, parent);
                for item in &w.items {
                    self.with_item(item, id);
                }
                self.block(&w.body, "body", w.range, id);
            }
            Stmt::Match(m) => {
                let id = self.push("Match", field, String::new(), m.range, parent);
                self.expr(&m.subject, Some("subject"), id);
                for case in &m.cases {
                    self.match_case(case, id);
                }
            }
            Stmt::Raise(r) => {
                let id = self.push("Raise", field, String::new(), r.range, parent);
                if let Some(e) = &r.exc {
                    self.expr(e, Some("exc"), id);
                }
                if let Some(c) = &r.cause {
                    self.expr(c, Some("cause"), id);
                }
            }
            Stmt::Try(t) => {
                let mark = if t.is_star { "star" } else { "" };
                let id = self.push("Try", field, mark.into(), t.range, parent);
                self.block(&t.body, "body", t.range, id);
                for ExceptHandler::ExceptHandler(h) in &t.handlers {
                    let hid = self.push("ExceptHandler", Some("handlers"), String::new(), h.range, id);
                    if let Some(ty) = &h.type_ {
                        self.expr(ty, Some("type"), hid);
                    }
                    if let Some(name) = &h.name {
                        self.ident(name, Some("name"), hid);
                    }
                    self.block(&h.body, "body", h.range, hid);
                }
                if !t.orelse.is_empty() {
                    self.block(&t.orelse, "orelse", t.range, id);
                }
                if !t.finalbody.is_empty() {
                    self.block(&t.finalbody, "finalbody", t.range, id);
                }
            }
            Stmt::Assert(a) => {
                let id = self.push("Assert", field, String::new(), a.range, parent);
                self.expr(&a.test, Some("test"), id);
                if let Some(msg) = &a.msg {
                    self.expr(msg, Some("msg"), id);
                }
            }
            Stmt::Import(imp) => {
                let id = self.push("Import", field, String::new(), imp.range, parent);
                for alias in &imp.names {
                    self.alias(alias, id);
                }
            }
            Stmt::ImportFrom(imp) => {
                let mark = ".".repeat(imp.level as usize);
                let id = self.push("ImportFrom", field, mark, imp.range, parent);
                if let Some(m) = &imp.module {
                    self.ident(m, Some("module"), id);
                }
                for alias in &imp.names {
                    self.alias(alias, id);
                }
            }
            Stmt::Global(g) => {
                let id = self.push("Global", field, String::new(), g.range, parent);
                for name in &g.names {
                    self.ident(name, Some("names"), id);
                }
            }
            Stmt::Nonlocal(n) => {
                let id = self.push("Nonlocal", field, String::new(), n.range, parent);
                for name in &n.names {
                    self.ident(name, Some("names"), id);
                }
            }
            Stmt::Expr(e) => {
                let id = self.push("ExprStmt", field, String::new(), e.range, parent);
                self.expr(&e.value, Some("value"), id);
            }
            Stmt::Pass(p) => {
                self.push("Pass", field, String::new(), p.range, parent);
            }
            Stmt::Break(b) => {
                self.push("Break", field, String::new(), b.range, parent);
            }
            Stmt::Continue(c) => {
                self.push("Continue", field, String::new(), c.range, parent);
            }
            Stmt::IpyEscapeCommand(e) => {
                self.push("IpyEscapeCommand", field, String::new(), e.range, parent);
            }
        }
    }

    fn expr(&mut self, expr: &Expr, field: Option<&'static str>, parent: u32) {
        match expr {
            Expr::BoolOp(b) => {
                let mark = match b.op {
                    BoolOp::And => "and",
                    BoolOp::Or => "or",
                };
                let id = self.push("BoolOp", field, mark.into(), b.range, parent);
                for val in &b.values {
                    self.expr(val, Some("values"), id);
                }
            }
            Expr::Named(n) => {
                let id = self.push("Named", field, ":=".into(), n.range, parent);
                self.expr(&n.target, Some("target"), id);
                self.expr(&n.value, Some("value"), id);
            }
            Expr::BinOp(b) => {
                let id = self.push("BinOp", field, op_mark(b.op).into(), b.range, parent);
                self.expr(&b.left, Some("left"), id);
                self.expr(&b.right, Some("right"), id);
            }
            Expr::UnaryOp(u) => {
                let mark = match u.op {
                    UnaryOp::Invert => "~",
                    UnaryOp::Not => "not",
                    UnaryOp::UAdd => "+",
                    UnaryOp::USub => "-",
                };
                let id = self.push("UnaryOp", field, mark.into(), u.range, parent);
                self.expr(&u.operand, Some("operand"), id);
            }
            Expr::Lambda(l) => {
                let id = self.push("Lambda", field, String::new(), l.range, parent);
                if let Some(params) = &l.parameters {
                    self.parameters(params, id);
                }
                self.expr(&l.body, Some("body"), id);
            }
            Expr::If(i) => {
                let id = self.push("IfExp", field, String::new(), i.range, parent);
                self.expr(&i.test, Some("test"), id);
                self.expr(&i.body, Some("body"), id);
                self.expr(&i.orelse, Some("orelse"), id);
            }
            Expr::Dict(d) => {
                let id = self.push("Dict", field, String::new(), d.range, parent);
                for item in &d.items {
                    let irange = match &item.key {
                        Some(k) => TextRange::new(k.range().start(), item.value.range().end()),
                        None => item.value.range(),
                    };
                    let iid = self.push("DictItem", Some("items"), String::new(), irange, id);
                    if let Some(k) = &item.key {
                        self.expr(k, Some("key"), iid);
                    }
                    self.expr(&item.value, Some("value"), iid);
                }
            }
            Expr::Set(s) => {
                let id = self.push("Set", field, String::new(), s.range, parent);
                for elt in &s.elts {
                    self.expr(elt, Some("elts"), id);
                }
            }
            Expr::ListComp(c) => {
                let id = self.push("ListComp", field, String::new(), c.range, parent);
                self.expr(&c.elt, Some("elt"), id);
                for comp in &c.generators {
                    self.comprehension(comp, id);
                }
            }
            Expr::SetComp(c) => {
                let id = self.push("SetComp", field, String::new(), c.range, parent);
                self.expr(&c.elt, Some("elt"), id);
                for comp in &c.generators {
                    self.comprehension(comp, id);
                }
            }
            Expr::DictComp(c) => {
                let id = self.push("DictComp", field, String::new(), c.range, parent);
                if let Some(k) = &c.key {
                    self.expr(k, Some("key"), id);
                }
                self.expr(&c.value, Some("value"), id);
                for comp in &c.generators {
                    self.comprehension(comp, id);
                }
            }
            Expr::Generator(c) => {
                let id = self.push("Generator", field, String::new(), c.range, parent);
                self.expr(&c.elt, Some("elt"), id);
                for comp in &c.generators {
                    self.comprehension(comp, id);
                }
            }
            Expr::Await(a) => {
                let id = self.push("Await", field, String::new(), a.range, parent);
                self.expr(&a.value, Some("value"), id);
            }
            Expr::Yield(y) => {
                let id = self.push("Yield", field, String::new(), y.range, parent);
                if let Some(v) = &y.value {
                    self.expr(v, Some("value"), id);
                }
            }
            Expr::YieldFrom(y) => {
                let id = self.push("YieldFrom", field, String::new(), y.range, parent);
                self.expr(&y.value, Some("value"), id);
            }
            Expr::Compare(c) => {
                let marks = c.ops.iter().map(|op| cmp_mark(*op)).collect::<Vec<_>>().join(" ");
                let id = self.push("Compare", field, marks, c.range, parent);
                for operand in &c.operands {
                    self.expr(operand, Some("operands"), id);
                }
            }
            Expr::Call(c) => {
                let id = self.push("Call", field, String::new(), c.range(), parent);
                self.expr(&c.func, Some("func"), id);
                self.arguments(&c.arguments, id);
            }
            Expr::FString(f) => {
                let id = self.push("FString", field, String::new(), f.range, parent);
                for part in f.value.iter() {
                    match part {
                        FStringPartRef::Literal(lit) => {
                            self.push("FStringLiteral", Some("parts"), String::new(), lit.range, id);
                        }
                        FStringPartRef::FString(fs) => {
                            for elem in fs.elements.iter() {
                                match elem {
                                    InterpolatedStringElement::Literal(lit) => {
                                        self.push("FStringLiteral", Some("parts"), String::new(), lit.range, id);
                                    }
                                    InterpolatedStringElement::Interpolation(interp) => {
                                        let iid = self.push("FStringInterpolation", Some("parts"), String::new(), interp.range, id);
                                        self.expr(&interp.expression, Some("expression"), iid);
                                        if let Some(spec) = &interp.format_spec {
                                            self.push("FStringLiteral", Some("format_spec"), String::new(), spec.range, iid);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Expr::TString(t) => {
                self.push("TString", field, String::new(), t.range, parent);
            }
            Expr::StringLiteral(s) => {
                self.push("StringLiteral", field, String::new(), s.range, parent);
            }
            Expr::BytesLiteral(b) => {
                self.push("BytesLiteral", field, String::new(), b.range, parent);
            }
            Expr::NumberLiteral(n) => {
                self.push("NumberLiteral", field, String::new(), n.range, parent);
            }
            Expr::BooleanLiteral(b) => {
                self.push("BooleanLiteral", field, b.value.to_string(), b.range, parent);
            }
            Expr::NoneLiteral(n) => {
                self.push("NoneLiteral", field, String::new(), n.range, parent);
            }
            Expr::EllipsisLiteral(e) => {
                self.push("EllipsisLiteral", field, String::new(), e.range, parent);
            }
            Expr::Attribute(a) => {
                let id = self.push("Attribute", field, String::new(), a.range, parent);
                self.expr(&a.value, Some("value"), id);
                self.ident(&a.attr, Some("attr"), id);
            }
            Expr::Subscript(s) => {
                let id = self.push("Subscript", field, String::new(), s.range, parent);
                self.expr(&s.value, Some("value"), id);
                self.expr(&s.slice, Some("slice"), id);
            }
            Expr::Starred(s) => {
                let id = self.push("Starred", field, "*".into(), s.range, parent);
                self.expr(&s.value, Some("value"), id);
            }
            Expr::Name(n) => {
                self.push("Name", field, String::new(), n.range, parent);
            }
            Expr::List(l) => {
                let id = self.push("List", field, String::new(), l.range, parent);
                for elt in &l.elts {
                    self.expr(elt, Some("elts"), id);
                }
            }
            Expr::Tuple(t) => {
                let id = self.push("Tuple", field, String::new(), t.range, parent);
                for elt in &t.elts {
                    self.expr(elt, Some("elts"), id);
                }
            }
            Expr::Slice(s) => {
                let id = self.push("Slice", field, String::new(), s.range, parent);
                if let Some(l) = &s.lower {
                    self.expr(l, Some("lower"), id);
                }
                if let Some(u) = &s.upper {
                    self.expr(u, Some("upper"), id);
                }
                if let Some(st) = &s.step {
                    self.expr(st, Some("step"), id);
                }
            }
            Expr::IpyEscapeCommand(e) => {
                self.push("IpyEscapeCommand", field, String::new(), e.range, parent);
            }
        }
    }

    fn pattern(&mut self, pat: &Pattern, field: Option<&'static str>, parent: u32) {
        match pat {
            Pattern::MatchValue(v) => {
                let id = self.push("MatchValue", field, String::new(), v.range, parent);
                self.expr(&v.value, Some("value"), id);
            }
            Pattern::MatchSingleton(s) => {
                let mark = format!("{:?}", s.value);
                self.push("MatchSingleton", field, mark, s.range, parent);
            }
            Pattern::MatchSequence(s) => {
                let id = self.push("MatchSequence", field, String::new(), s.range, parent);
                for p in &s.patterns {
                    self.pattern(p, Some("patterns"), id);
                }
            }
            Pattern::MatchMapping(m) => {
                let id = self.push("MatchMapping", field, String::new(), m.range, parent);
                for item in &m.items {
                    match item {
                        MappingPatternItem::KeyPatternPair { key, pattern } => {
                            self.expr(key, Some("keys"), id);
                            self.pattern(pattern, Some("patterns"), id);
                        }
                        MappingPatternItem::Rest(rest) => {
                            self.ident(rest, Some("rest"), id);
                        }
                    }
                }
            }
            Pattern::MatchClass(c) => {
                let id = self.push("MatchClass", field, String::new(), c.range, parent);
                self.expr(&c.cls, Some("cls"), id);
                for item in &c.arguments.items {
                    match item {
                        PatternOrKeyword::Pattern(p) => self.pattern(p, Some("patterns"), id),
                        PatternOrKeyword::Keyword(kw) => {
                            self.ident(&kw.attr, Some("kwd_attrs"), id);
                            self.pattern(&kw.pattern, Some("kwd_patterns"), id);
                        }
                    }
                }
            }
            Pattern::MatchStar(s) => {
                let id = self.push("MatchStar", field, "*".into(), s.range, parent);
                if let Some(name) = &s.name {
                    self.ident(name, Some("name"), id);
                }
            }
            Pattern::MatchAs(a) => {
                let id = self.push("MatchAs", field, String::new(), a.range, parent);
                if let Some(p) = &a.pattern {
                    self.pattern(p, Some("pattern"), id);
                }
                if let Some(name) = &a.name {
                    self.ident(name, Some("name"), id);
                }
            }
            Pattern::MatchOr(o) => {
                let id = self.push("MatchOr", field, "|".into(), o.range, parent);
                for p in &o.patterns {
                    self.pattern(p, Some("patterns"), id);
                }
            }
        }
    }
}

fn op_mark(op: Operator) -> &'static str {
    match op {
        Operator::Add => "+",
        Operator::Sub => "-",
        Operator::Mult => "*",
        Operator::MatMult => "@",
        Operator::Div => "/",
        Operator::Mod => "%",
        Operator::Pow => "**",
        Operator::LShift => "<<",
        Operator::RShift => ">>",
        Operator::BitOr => "|",
        Operator::BitXor => "^",
        Operator::BitAnd => "&",
        Operator::FloorDiv => "//",
    }
}

fn cmp_mark(op: CmpOp) -> &'static str {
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
