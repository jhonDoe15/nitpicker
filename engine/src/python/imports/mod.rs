mod flags;
use super::Lines;
use flags::Flags;
use ruff_python_ast::{
    Alias, ExceptHandler, Expr, Stmt, StmtIf,
    statement_visitor::{self, StatementVisitor},
};
use ruff_text_size::Ranged;
use serde_json::{Value, json};
use std::collections::HashMap;

fn parts(s: &Stmt) -> Option<(u32, Option<&str>, &[Alias])> {
    match s {
        Stmt::Import(n) => Some((0, None, &n.names)),
        Stmt::ImportFrom(n) => Some((n.level, n.module.as_deref(), &n.names)),
        _ => None,
    }
}

#[derive(Default, Clone, Copy)]
struct State {
    local: bool,
    guarded: bool,
    types: bool,
    alternative: bool,
    depth: usize,
}

struct Scan<'a> {
    lines: &'a Lines,
    flags: Flags,
    state: State,
    imports: Vec<Value>,
    flat: Vec<(usize, Value)>,
    bindings: Vec<Vec<String>>,
}

impl Scan<'_> {
    fn record(&mut self, s: &Stmt, level: u32, module: Option<&str>, aliases: &[Alias]) {
        let state = self.state;
        let plain = s.is_import_stmt();
        let mut bindings = Vec::new();
        let mut names = Vec::new();
        let mut pairs = Vec::new();
        for a in aliases {
            let name = a.name.as_str();
            let alias = a.asname.as_deref();
            bindings.push(
                alias
                    .unwrap_or_else(|| {
                        if plain {
                            name.split('.').next().unwrap_or(name)
                        } else {
                            name
                        }
                    })
                    .to_string(),
            );
            names.push(name);
            pairs.push(json!({"name":name,"alias":alias}));
            let item = if plain {
                json!({"module":name,"asname":alias})
            } else {
                json!({"module":module,"level":level,"name":name,"asname":alias})
            };
            self.flat.push((state.depth, item));
        }
        self.bindings.push(bindings);
        self.imports.push(
            json!({"level":level,"module":module,"names":names,"typeOnly":state.types,
                "guarded":state.guarded,"local":state.local,"line":self.lines.line(s.start()),
                "conditional":state.alternative,"aliases":pairs}),
        );
    }

    fn branches(&mut self, n: &StmtIf) {
        let mut seen = HashMap::new();
        let first = self.imports.len();
        let mut branch = 0;
        let mut current = n;
        loop {
            let mut nested = None;
            for (index, (test, body)) in std::iter::once((Some(current.test.as_ref()), current.body.as_slice()))
                .chain(
                    current
                        .elif_else_clauses
                        .iter()
                        .map(|c| (c.test.as_ref(), c.body.as_slice())),
                )
                .enumerate()
            {
                if test.is_some() && index > 0 {
                    self.state.depth += 1;
                }
                if test.is_none()
                    && let [Stmt::If(child)] = body
                {
                    self.state.depth += 1;
                    nested = Some(child);
                    break;
                }
                let (yes, no, guard) = test.map_or((false, false, false), |e| self.flags.branch(e));
                self.state.guarded |= guard;
                let outer = self.state.types;
                self.state.types |= yes;
                let start = self.imports.len();
                self.visit_body(body);
                self.state.types = outer || no;
                for i in start..self.imports.len() {
                    for name in &self.bindings[i] {
                        let (other, shared) = seen.entry(name.clone()).or_insert((branch, false));
                        *shared |= *other != branch;
                    }
                }
                branch += 1;
            }
            let Some(child) = nested else { break };
            current = child;
        }
        for i in first..self.imports.len() {
            if self.bindings[i].iter().any(|name| seen[name].1) {
                self.imports[i]["conditional"] = json!(true);
            }
        }
    }
}

impl<'a> StatementVisitor<'a> for Scan<'_> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        if let Some((level, module, aliases)) = parts(s) {
            return self.record(s, level, module, aliases);
        }
        let outer = self.state;
        self.state.depth += 1;
        match s {
            Stmt::If(n) => self.branches(n),
            Stmt::Try(n) => {
                let guarded = n.handlers.iter().any(flags::catches);
                self.state.guarded |= guarded;
                self.state.alternative |= guarded;
                self.visit_body(&n.body);
                self.state.depth += 1;
                for h @ ExceptHandler::ExceptHandler(handler) in &n.handlers {
                    self.state.alternative = outer.alternative || flags::catches(h);
                    self.visit_body(&handler.body);
                }
                self.state.depth -= 1;
                self.state.alternative = outer.alternative;
                self.state.guarded = true;
                self.visit_body(&n.orelse);
                self.state.guarded = outer.guarded;
                self.visit_body(&n.finalbody);
            }
            _ => {
                self.state.local |= s.is_function_def_stmt();
                self.state.depth += usize::from(s.is_match_stmt());
                self.state.guarded |= matches!(s,Stmt::With(n) if flags::suppresses(n));
                statement_visitor::walk_stmt(self, s)
            }
        }
        self.state = outer;
    }
}

fn exports(body: &[Stmt]) -> Vec<String> {
    let mut names = Vec::new();
    for s in body {
        let Stmt::Assign(a) = s else { continue };
        if !a.targets.iter().any(|t| matches!(t,Expr::Name(n) if n.id=="__all__")) {
            continue;
        }
        let items = match &*a.value {
            Expr::List(n) => n.elts.as_slice(),
            Expr::Tuple(n) => n.elts.as_slice(),
            _ => continue,
        };
        for e in items {
            if let Expr::StringLiteral(n) = e {
                names.push(n.value.to_str().to_string())
            }
        }
    }
    names
}

pub fn scan(body: &[Stmt], file: &str, lines: &Lines) -> (Vec<Value>, Vec<Value>) {
    let mut scan = Scan {
        lines,
        flags: Flags::of(body),
        state: State::default(),
        imports: vec![],
        flat: vec![],
        bindings: vec![],
    };
    scan.visit_body(body);
    if matches!(file.rsplit('/').next(), Some("__init__.py" | "__init__.pyi")) {
        let names = exports(body);
        if !names.is_empty() {
            scan.imports
                .push(json!({"level":1,"module":null,"names":names,"typeOnly":true,"exported":true}))
        }
    }
    scan.flat.sort_by_key(|(depth, _)| *depth);
    (scan.imports, scan.flat.into_iter().map(|(_, value)| value).collect())
}
