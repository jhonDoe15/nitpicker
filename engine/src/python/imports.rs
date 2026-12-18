//! Python import scan: exact port of `languages/python/adapters/import-scan.py`.
use super::PythonFile;
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{
    BoolOp, ElifElseClause, ExceptHandler, Expr, ModModule, Stmt, StmtIf, StmtTry, UnaryOp,
};
use ruff_text_size::{Ranged, TextSize};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const TYPE_CHECKING: &str = "TYPE_CHECKING";
const TYPING_MODULES: &[&str] = &["typing", "typing_extensions"];
const IMPORT_ERRORS: &[&str] = &["ImportError", "ModuleNotFoundError", "Exception", "BaseException"];
const ENVIRONMENT_MODULES: &[&str] = &["sys", "platform"];
const ENVIRONMENT_NAMES: &[&str] = &["version_info", "find_spec", "platform", "environ", "getenv"];
const INITIALIZERS: &[&str] = &["__init__.py", "__init__.pyi"];

static FLAG_RE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^_*[A-Z][A-Z0-9_]*$").expect("flag regex"));

#[derive(Clone, Debug, Serialize)]
pub struct ImportAlias {
    pub name: String,
    pub alias: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ImportStatement {
    pub level: u32,
    pub module: Option<String>,
    pub names: Vec<String>,
    #[serde(rename = "typeOnly")]
    pub type_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guarded: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditional: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aliases: Option<Vec<ImportAlias>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exported: Option<bool>,
}

struct TypeCheckingFlags {
    names: HashSet<String>,
    modules: HashSet<String>,
}

fn is_false_assignment(stmt: &Stmt) -> bool {
    let Stmt::Assign(assign) = stmt else { return false };
    let Expr::BooleanLiteral(lit) = assign.value.as_ref() else { return false };
    !lit.value
        && assign
            .targets
            .iter()
            .any(|t| matches!(t, Expr::Name(n) if n.id.as_str() == TYPE_CHECKING))
}

struct TcCollector {
    names: HashSet<String>,
    modules: HashSet<String>,
}

impl<'a> Visitor<'a> for TcCollector {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ImportFrom(imp) => {
                if imp.module.as_deref().is_some_and(|m| TYPING_MODULES.contains(&m)) {
                    for alias in &imp.names {
                        if alias.name.as_str() == TYPE_CHECKING {
                            let bound = alias.asname.as_ref().unwrap_or(&alias.name);
                            self.names.insert(bound.to_string());
                        }
                    }
                }
            }
            Stmt::Import(imp) => {
                for alias in &imp.names {
                    if TYPING_MODULES.contains(&alias.name.as_str()) {
                        let bound = alias.asname.as_ref().unwrap_or(&alias.name);
                        self.modules.insert(bound.to_string());
                    }
                }
            }
            _ => walk_stmt(self, stmt),
        }
    }
}

fn type_checking_names(module: &ModModule) -> TypeCheckingFlags {
    let mut collector = TcCollector { names: HashSet::new(), modules: HashSet::new() };
    collector.visit_body(&module.body);
    if module.body.iter().any(is_false_assignment) {
        collector.names.insert(TYPE_CHECKING.to_string());
    }
    TypeCheckingFlags { names: collector.names, modules: collector.modules }
}

fn is_type_checking(test: &Expr, flags: &TypeCheckingFlags) -> bool {
    match test {
        Expr::Name(n) => flags.names.contains(n.id.as_str()),
        Expr::Attribute(a) => {
            a.attr.as_str() == TYPE_CHECKING
                && matches!(a.value.as_ref(), Expr::Name(n) if flags.modules.contains(n.id.as_str()))
        }
        Expr::BoolOp(b) if b.op == BoolOp::And => {
            b.values.iter().any(|v| is_type_checking(v, flags))
        }
        _ => false,
    }
}

struct NamesCollector {
    names: HashSet<String>,
}

impl<'a> Visitor<'a> for NamesCollector {
    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(n) => {
                self.names.insert(n.id.to_string());
            }
            Expr::Attribute(a) => {
                self.names.insert(a.attr.to_string());
                self.visit_expr(&a.value);
            }
            _ => walk_expr(self, expr),
        }
    }
}

fn names_in_expr(expr: &Expr) -> HashSet<String> {
    let mut collector = NamesCollector { names: HashSet::new() };
    collector.visit_expr(expr);
    collector.names
}

fn catches_import_error(handler: &ExceptHandler) -> bool {
    let ExceptHandler::ExceptHandler(h) = handler;
    match &h.type_ {
        None => true,
        Some(ty) => names_in_expr(ty).iter().any(|n| IMPORT_ERRORS.contains(&n.as_str())),
    }
}

fn guards_imports(try_stmt: &StmtTry) -> bool {
    try_stmt.handlers.iter().any(catches_import_error)
}

fn suppresses_import_error(items: &[ruff_python_ast::WithItem]) -> bool {
    items.iter().any(|item| {
        let Expr::Call(call) = &item.context_expr else { return false };
        names_in_expr(&call.func).contains("suppress")
            && call
                .arguments
                .args
                .iter()
                .any(|arg| names_in_expr(arg).iter().any(|n| IMPORT_ERRORS.contains(&n.as_str())))
    })
}

struct ImportNodeCollector<'a> {
    found: Vec<&'a Stmt>,
}

impl<'a> Visitor<'a> for ImportNodeCollector<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if matches!(stmt, Stmt::Import(_) | Stmt::ImportFrom(_)) {
            self.found.push(stmt);
        } else {
            walk_stmt(self, stmt);
        }
    }
}

fn import_nodes_in<'a>(stmts: &'a [Stmt]) -> Vec<&'a Stmt> {
    let mut collector = ImportNodeCollector { found: Vec::new() };
    collector.visit_body(stmts);
    collector.found
}

fn bound_names(stmt: &Stmt) -> HashSet<String> {
    let mut out = HashSet::new();
    match stmt {
        Stmt::Import(imp) => {
            for alias in &imp.names {
                if let Some(asname) = &alias.asname {
                    out.insert(asname.to_string());
                } else {
                    out.insert(alias.name.split('.').next().unwrap_or("").to_string());
                }
            }
        }
        Stmt::ImportFrom(imp) => {
            for alias in &imp.names {
                let name = alias.asname.as_ref().unwrap_or(&alias.name);
                out.insert(name.to_string());
            }
        }
        _ => {}
    }
    out
}

fn fallback_imports(try_stmt: &StmtTry, out: &mut HashSet<TextSize>) {
    let handlers: Vec<&ExceptHandler> = try_stmt.handlers.iter().filter(|h| catches_import_error(h)).collect();
    if handlers.is_empty() {
        return;
    }
    for imp in import_nodes_in(&try_stmt.body) {
        out.insert(imp.range().start());
    }
    for ExceptHandler::ExceptHandler(h) in handlers {
        for imp in import_nodes_in(&h.body) {
            out.insert(imp.range().start());
        }
    }
}

fn gated_imports(if_stmt: &StmtIf, out: &mut HashSet<TextSize>) {
    let mut branches: Vec<&[Stmt]> = vec![&if_stmt.body];
    for clause in &if_stmt.elif_else_clauses {
        branches.push(&clause.body);
    }
    let per_branch: Vec<Vec<&Stmt>> = branches.into_iter().map(import_nodes_in).collect();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for nodes in &per_branch {
        let mut branch_names = HashSet::new();
        for node in nodes {
            branch_names.extend(bound_names(node));
        }
        for name in branch_names {
            *counts.entry(name).or_insert(0) += 1;
        }
    }
    let shared: HashSet<&str> = counts
        .iter()
        .filter(|(_, count)| **count >= 2)
        .map(|(name, _)| name.as_str())
        .collect();
    for nodes in per_branch {
        for node in nodes {
            if bound_names(node).iter().any(|n| shared.contains(n.as_str())) {
                out.insert(node.range().start());
            }
        }
    }
}

struct AlternativeCollector {
    found: HashSet<TextSize>,
}

impl<'a> Visitor<'a> for AlternativeCollector {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Try(t) => fallback_imports(t, &mut self.found),
            Stmt::If(i) => gated_imports(i, &mut self.found),
            _ => {}
        }
        walk_stmt(self, stmt);
    }
}

fn alternative_imports(module: &ModModule) -> HashSet<TextSize> {
    let mut collector = AlternativeCollector { found: HashSet::new() };
    collector.visit_body(&module.body);
    collector.found
}

fn stored_names(expr: &Expr) -> HashSet<String> {
    struct Stored {
        names: HashSet<String>,
    }
    impl<'a> Visitor<'a> for Stored {
        fn visit_expr(&mut self, expr: &'a Expr) {
            if let Expr::Name(n) = expr {
                self.names.insert(n.id.to_string());
            } else {
                walk_expr(self, expr);
            }
        }
    }
    let mut s = Stored { names: HashSet::new() };
    s.visit_expr(expr);
    s.names
}

fn is_constant_expr(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::StringLiteral(_)
            | Expr::BytesLiteral(_)
            | Expr::NumberLiteral(_)
            | Expr::BooleanLiteral(_)
            | Expr::NoneLiteral(_)
            | Expr::EllipsisLiteral(_)
    )
}

fn assigned_marker(stmt: &Stmt) -> HashSet<String> {
    match stmt {
        Stmt::Import(imp) => imp
            .names
            .iter()
            .map(|a| a.asname.as_ref().unwrap_or(&a.name).split('.').next().unwrap_or("").to_string())
            .collect(),
        Stmt::ImportFrom(imp) => imp
            .names
            .iter()
            .map(|a| a.asname.as_ref().unwrap_or(&a.name).split('.').next().unwrap_or("").to_string())
            .collect(),
        Stmt::Assign(a) if is_constant_expr(&a.value) => {
            a.targets.iter().flat_map(stored_names).collect()
        }
        Stmt::AnnAssign(a) if a.value.as_deref().is_some_and(is_constant_expr) => {
            stored_names(&a.target)
        }
        _ => HashSet::new(),
    }
}

struct EnvTest<'a> {
    flags: &'a HashSet<String>,
    flag_names: bool,
    matched: bool,
}

impl<'a> Visitor<'a> for EnvTest<'_> {
    fn visit_expr(&mut self, expr: &'a Expr) {
        if self.matched {
            return;
        }
        if let Expr::Attribute(attr) = expr {
            if let Expr::Name(base) = attr.value.as_ref() {
                if ENVIRONMENT_MODULES.contains(&base.id.as_str())
                    || (base.id.as_str() == "os" && attr.attr.as_str() == "name")
                {
                    self.matched = true;
                    return;
                }
            }
        }
        if matches!(expr, Expr::Name(_) | Expr::Attribute(_)) {
            let found = names_in_expr(expr);
            if found.iter().any(|n| ENVIRONMENT_NAMES.contains(&n.as_str()) || self.flags.contains(n)) {
                self.matched = true;
                return;
            }
            if self.flag_names && found.iter().any(|n| FLAG_RE.is_match(n)) {
                self.matched = true;
                return;
            }
        }
        walk_expr(self, expr);
    }
}

fn tests_environment(test: &Expr, flags: &HashSet<String>, flag_names: bool) -> bool {
    let mut visitor = EnvTest { flags, flag_names, matched: false };
    visitor.visit_expr(test);
    visitor.matched
}

fn import_flags(module: &ModModule) -> HashSet<String> {
    struct MarkerWalk<'a> {
        flags: &'a mut HashSet<String>,
    }
    impl<'a> Visitor<'a> for MarkerWalk<'_> {
        fn visit_stmt(&mut self, stmt: &'a Stmt) {
            self.flags.extend(assigned_marker(stmt));
            walk_stmt(self, stmt);
        }
    }

    struct FlagCollector {
        flags: HashSet<String>,
    }
    impl<'a> Visitor<'a> for FlagCollector {
        fn visit_stmt(&mut self, stmt: &'a Stmt) {
            match stmt {
                Stmt::Try(t) if guards_imports(t) => {
                    let mut mw = MarkerWalk { flags: &mut self.flags };
                    mw.visit_body(&t.body);
                    mw.visit_body(&t.orelse);
                }
                Stmt::Assign(a) => {
                    if tests_environment(&a.value, &HashSet::new(), false) {
                        for target in &a.targets {
                            self.flags.extend(stored_names(target));
                        }
                    }
                }
                Stmt::AnnAssign(a) => {
                    if let Some(val) = &a.value {
                        if tests_environment(val, &HashSet::new(), false) {
                            self.flags.extend(stored_names(&a.target));
                        }
                    }
                }
                _ => {}
            }
            walk_stmt(self, stmt);
        }
    }

    let mut collector = FlagCollector { flags: HashSet::new() };
    collector.visit_body(&module.body);
    collector.flags
}

#[derive(Clone, Copy)]
struct State {
    type_only: bool,
    guarded: bool,
    local: bool,
}

struct ImportCollector<'a> {
    file: &'a PythonFile,
    tc_flags: TypeCheckingFlags,
    alternatives: HashSet<TextSize>,
    environment: HashSet<String>,
    found: Vec<ImportStatement>,
}

impl<'a> ImportCollector<'a> {
    fn visit_suite(&mut self, stmts: &[Stmt], state: State) {
        for stmt in stmts {
            self.visit_stmt(stmt, state);
        }
    }

    fn visit_if_chain(&mut self, test: &Expr, body: &[Stmt], rest: &[ElifElseClause], state: State) {
        let tc = is_type_checking(test, &self.tc_flags);
        let negated_tc = matches!(test, Expr::UnaryOp(u) if u.op == UnaryOp::Not && is_type_checking(&u.operand, &self.tc_flags));
        if tc {
            self.visit_suite(body, State { type_only: true, ..state });
            self.visit_clauses(rest, state);
        } else if negated_tc {
            self.visit_suite(body, state);
            self.visit_clauses(rest, State { type_only: true, ..state });
        } else {
            let guards = tests_environment(test, &self.environment, true);
            let next = State { guarded: state.guarded || guards, ..state };
            self.visit_suite(body, next);
            self.visit_clauses(rest, next);
        }
    }

    fn visit_clauses(&mut self, clauses: &[ElifElseClause], state: State) {
        let Some((first, tail)) = clauses.split_first() else { return };
        if let Some(test) = &first.test {
            self.visit_if_chain(test, &first.body, tail, state);
        } else {
            self.visit_suite(&first.body, state);
        }
    }

    fn visit_stmt(&mut self, stmt: &Stmt, state: State) {
        match stmt {
            Stmt::Import(imp) => {
                self.found.push(ImportStatement {
                    level: 0,
                    module: None,
                    names: imp.names.iter().map(|a| a.name.to_string()).collect(),
                    type_only: state.type_only,
                    guarded: Some(state.guarded),
                    local: Some(state.local),
                    line: Some(self.file.lines.line(imp.range.start().to_usize())),
                    conditional: Some(self.alternatives.contains(&imp.range.start())),
                    aliases: Some(
                        imp.names
                            .iter()
                            .map(|a| ImportAlias {
                                name: a.name.to_string(),
                                alias: a.asname.as_ref().map(|x| x.to_string()),
                            })
                            .collect(),
                    ),
                    exported: None,
                });
            }
            Stmt::ImportFrom(imp) => {
                self.found.push(ImportStatement {
                    level: imp.level,
                    module: imp.module.as_ref().map(|m| m.to_string()),
                    names: imp.names.iter().map(|a| a.name.to_string()).collect(),
                    type_only: state.type_only,
                    guarded: Some(state.guarded),
                    local: Some(state.local),
                    line: Some(self.file.lines.line(imp.range.start().to_usize())),
                    conditional: Some(self.alternatives.contains(&imp.range.start())),
                    aliases: Some(
                        imp.names
                            .iter()
                            .map(|a| ImportAlias {
                                name: a.name.to_string(),
                                alias: a.asname.as_ref().map(|x| x.to_string()),
                            })
                            .collect(),
                    ),
                    exported: None,
                });
            }
            Stmt::If(if_stmt) => {
                self.visit_if_chain(&if_stmt.test, &if_stmt.body, &if_stmt.elif_else_clauses, state);
            }
            Stmt::Try(t) => {
                let guards = guards_imports(t);
                let body_state = State { guarded: state.guarded || guards, ..state };
                self.visit_suite(&t.body, body_state);
                for ExceptHandler::ExceptHandler(h) in &t.handlers {
                    self.visit_suite(&h.body, body_state);
                }
                self.visit_suite(&t.orelse, State { guarded: true, ..state });
                self.visit_suite(&t.finalbody, state);
            }
            Stmt::With(w) => {
                let guards = suppresses_import_error(&w.items);
                self.visit_suite(&w.body, State { guarded: state.guarded || guards, ..state });
            }
            Stmt::FunctionDef(f) => {
                self.visit_suite(&f.body, State { local: true, ..state });
            }
            Stmt::ClassDef(c) => self.visit_suite(&c.body, state),
            Stmt::For(f) => {
                self.visit_suite(&f.body, state);
                self.visit_suite(&f.orelse, state);
            }
            Stmt::While(w) => {
                self.visit_suite(&w.body, state);
                self.visit_suite(&w.orelse, state);
            }
            Stmt::Match(m) => {
                for case in &m.cases {
                    self.visit_suite(&case.body, state);
                }
            }
            _ => {}
        }
    }
}

fn exported_names(module: &ModModule) -> Vec<String> {
    let mut found = Vec::new();
    for stmt in &module.body {
        let Stmt::Assign(assign) = stmt else { continue };
        let is_all = assign
            .targets
            .iter()
            .any(|t| matches!(t, Expr::Name(n) if n.id.as_str() == "__all__"));
        if !is_all {
            continue;
        }
        let elts = match assign.value.as_ref() {
            Expr::List(l) => &l.elts,
            Expr::Tuple(t) => &t.elts,
            _ => continue,
        };
        for elt in elts {
            if let Expr::StringLiteral(s) = elt {
                found.push(s.value.to_str().to_string());
            }
        }
    }
    found
}

pub fn imports_of(file: &PythonFile, relative: &str) -> Vec<ImportStatement> {
    let module = file.parsed.syntax();
    let mut collector = ImportCollector {
        file,
        tc_flags: type_checking_names(module),
        alternatives: alternative_imports(module),
        environment: import_flags(module),
        found: Vec::new(),
    };
    collector.visit_suite(&module.body, State { type_only: false, guarded: false, local: false });
    let basename = relative.rsplit('/').next().unwrap_or(relative);
    if INITIALIZERS.contains(&basename) {
        let names = exported_names(module);
        if !names.is_empty() {
            collector.found.push(ImportStatement {
                level: 1,
                module: None,
                names,
                type_only: true,
                guarded: None,
                local: None,
                line: None,
                conditional: None,
                aliases: None,
                exported: Some(true),
            });
        }
    }
    collector.found
}
