mod flags;
use super::Lines;
use flags::Flags;
use ruff_python_ast::{
    Alias, ExceptHandler, Expr, Stmt, StmtIf, StmtTry,
    statement_visitor::{self, StatementVisitor},
};
use ruff_text_size::Ranged;
use serde_json::{Value, json};
use std::collections::HashMap;

fn parts(s: &Stmt) -> Option<Parts<'_>> {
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

type Parts<'a> = (u32, Option<&'a str>, &'a [Alias]);
type Clause<'a> = (Option<&'a Expr>, &'a [Stmt]);

fn binding(alias: &Alias, plain: bool) -> String {
    let name = alias.name.as_str();
    let bound = match alias.asname.as_deref() {
        Some(asname) => asname,
        None if plain => name.split('.').next().unwrap_or(name),
        None => name,
    };
    bound.to_string()
}

fn clauses(statement: &StmtIf) -> impl Iterator<Item = Clause<'_>> {
    let own = (Some(statement.test.as_ref()), statement.body.as_slice());
    let others = statement
        .elif_else_clauses
        .iter()
        .map(|c| (c.test.as_ref(), c.body.as_slice()));
    std::iter::once(own).chain(others)
}

#[derive(Default)]
struct Branches {
    seen: HashMap<String, (usize, bool)>,
    count: usize,
}

impl Branches {
    fn add(&mut self, bindings: &[Vec<String>]) {
        let branch = self.count;
        for name in bindings.iter().flatten() {
            let (other, shared) = self.seen.entry(name.clone()).or_insert((branch, false));
            *shared |= *other != branch;
        }
        self.count += 1;
    }

    fn shares(&self, names: &[String]) -> bool {
        names.iter().any(|name| self.seen[name].1)
    }
}

impl Scan<'_> {
    fn record(&mut self, s: &Stmt, (level, module, aliases): Parts) {
        let state = self.state;
        let plain = s.is_import_stmt();
        for a in aliases {
            let (name, alias) = (a.name.as_str(), a.asname.as_deref());
            let item = if plain {
                json!({"module":name,"asname":alias})
            } else {
                json!({"module":module,"level":level,"name":name,"asname":alias})
            };
            self.flat.push((state.depth, item));
        }
        self.bindings.push(aliases.iter().map(|a| binding(a, plain)).collect());
        let names: Vec<_> = aliases.iter().map(|a| a.name.as_str()).collect();
        let pairs: Vec<_> = aliases
            .iter()
            .map(|a| json!({"name":a.name.as_str(),"alias":a.asname.as_deref()}))
            .collect();
        self.imports.push(
            json!({"level":level,"module":module,"names":names,"typeOnly":state.types,
                "guarded":state.guarded,"local":state.local,"line":self.lines.line(s.start()),
                "conditional":state.alternative,"aliases":pairs}),
        );
    }

    fn branches(&mut self, n: &StmtIf) {
        let first = self.imports.len();
        let mut found = Branches::default();
        let mut next = Some(n);
        while let Some(current) = next {
            next = self.chain(current, &mut found);
        }
        for i in first..self.imports.len() {
            if found.shares(&self.bindings[i]) {
                self.imports[i]["conditional"] = json!(true);
            }
        }
    }

    /// Reads one `if` chain and returns the `if` that its `else` holds alone.
    fn chain<'a>(&mut self, current: &'a StmtIf, found: &mut Branches) -> Option<&'a StmtIf> {
        for (index, (test, body)) in clauses(current).enumerate() {
            self.state.depth += usize::from(test.is_some() && index > 0);
            if test.is_none()
                && let [Stmt::If(child)] = body
            {
                self.state.depth += 1;
                return Some(child);
            }
            let start = self.imports.len();
            self.branch((test, body));
            found.add(&self.bindings[start..]);
        }
        None
    }

    fn branch(&mut self, (test, body): Clause) {
        let (yes, no, guard) = test.map_or((false, false, false), |e| self.flags.branch(e));
        self.state.guarded |= guard;
        let outer = self.state.types;
        self.state.types |= yes;
        self.visit_body(body);
        self.state.types = outer || no;
    }

    fn attempt(&mut self, n: &StmtTry, outer: State) {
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

    fn other<'a>(&mut self, s: &'a Stmt)
    where
        Self: StatementVisitor<'a>,
    {
        self.state.local |= s.is_function_def_stmt();
        self.state.depth += usize::from(s.is_match_stmt());
        self.state.guarded |= matches!(s,Stmt::With(n) if flags::suppresses(n));
        statement_visitor::walk_stmt(self, s);
    }
}

impl<'a> StatementVisitor<'a> for Scan<'_> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        if let Some(found) = parts(s) {
            return self.record(s, found);
        }
        let outer = self.state;
        self.state.depth += 1;
        match s {
            Stmt::If(n) => self.branches(n),
            Stmt::Try(n) => self.attempt(n, outer),
            _ => self.other(s),
        }
        self.state = outer;
    }
}

fn listed(statement: &Stmt) -> &[Expr] {
    let Stmt::Assign(a) = statement else { return &[] };
    if !a.targets.iter().any(|t| matches!(t,Expr::Name(n) if n.id=="__all__")) {
        return &[];
    }
    match &*a.value {
        Expr::List(n) => &n.elts,
        Expr::Tuple(n) => &n.elts,
        _ => &[],
    }
}

fn exports(body: &[Stmt]) -> Vec<String> {
    body.iter()
        .flat_map(listed)
        .filter_map(|e| match e {
            Expr::StringLiteral(n) => Some(n.value.to_str().to_string()),
            _ => None,
        })
        .collect()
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
                .push(json!({"level":1,"module":null,"names":names,"typeOnly":true,"exported":true}));
        }
    }
    scan.flat.sort_by_key(|(depth, _)| *depth);
    (scan.imports, scan.flat.into_iter().map(|(_, value)| value).collect())
}
