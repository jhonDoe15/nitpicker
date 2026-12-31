use super::{Lines, classes};
use ruff_python_ast::{
    self as ast, Expr, Stmt,
    visitor::{self, Visitor},
};
use ruff_text_size::Ranged;
use serde_json::{Value, json};

#[derive(Default)]
struct Body {
    statements: usize,
    depth: usize,
    deepest: usize,
    decisions: usize,
}

impl<'a> Visitor<'a> for Body {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.statements += 1;
        match stmt {
            Stmt::ClassDef(_) | Stmt::FunctionDef(_) => return,
            Stmt::If(_) | Stmt::While(_) | Stmt::For(_) => self.decisions += 1,
            _ => (),
        }
        let control = usize::from(matches!(
            stmt,
            Stmt::If(_) | Stmt::While(_) | Stmt::For(_) | Stmt::Match(_)
        ));
        self.depth += control;
        self.deepest = self.deepest.max(self.depth);
        visitor::walk_stmt(self, stmt);
        self.depth -= control;
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Lambda(_) => return,
            Expr::BoolOp(n) => self.decisions += n.values.len() - 1,
            Expr::If(_) => self.decisions += 1,
            _ => (),
        }
        visitor::walk_expr(self, expr);
    }

    fn visit_except_handler(&mut self, h: &'a ast::ExceptHandler) {
        self.decisions += 1;
        self.depth += 1;
        self.deepest = self.deepest.max(self.depth);
        visitor::walk_except_handler(self, h);
        self.depth -= 1;
    }

    fn visit_elif_else_clause(&mut self, c: &'a ast::ElifElseClause) {
        if c.test.is_some() {
            self.decisions += 1;
            self.statements += 1;
        }
        visitor::walk_elif_else_clause(self, c);
    }

    fn visit_comprehension(&mut self, c: &'a ast::Comprehension) {
        self.decisions += 1 + c.ifs.len();
        visitor::walk_comprehension(self, c);
    }

    fn visit_match_case(&mut self, c: &'a ast::MatchCase) {
        if c.guard.is_some() || !matches!(&c.pattern,ast::Pattern::MatchAs(p) if p.pattern.is_none()) {
            self.decisions += 1;
        }
        visitor::walk_match_case(self, c);
    }
}

pub struct Metrics<'a> {
    pub file: &'a str,
    pub lines: &'a Lines,
    pub functions: Vec<Value>,
    pub classes: Vec<Value>,
    pub owners: Vec<String>,
    pub method: bool,
    pub statement: usize,
    pub assigned: Option<(ruff_text_size::TextRange, String)>,
}

impl Metrics<'_> {
    fn qualified(&self, name: &str) -> String {
        self.owners
            .iter()
            .map(String::as_str)
            .chain([name])
            .collect::<Vec<_>>()
            .join(".")
    }

    fn omitted(&self, first: &Stmt) -> Option<usize> {
        let doc = matches!(first,Stmt::Expr(e) if matches!(&*e.value,Expr::StringLiteral(_)));
        doc.then(|| self.lines.line(first.end()) - self.lines.definition(first) + 1)
    }

    fn function(&mut self, n: &ast::StmtFunctionDef) {
        let start = self.lines.line(n.start());
        let end = self.lines.line(n.end());
        let body_start = self.lines.definition(&n.body[0]);
        let omitted = self.omitted(&n.body[0]);
        let mut body = Body::default();
        body.visit_body(&n.body[usize::from(omitted.is_some())..]);
        let args = &n.parameters;
        let receiver = self.method
            && !classes::decorated(&n.decorator_list, "staticmethod")
            && (!args.posonlyargs.is_empty() || !args.args.is_empty());
        let parameters = args.len() - usize::from(receiver);
        let overload = classes::decorated(&n.decorator_list, "overload");
        let definition = self.lines.line(n.name.start());
        self.functions
            .push(json!({"file":self.file,"name":self.qualified(&n.name),"start":start,
                "definition":definition,"bodyStart":body_start,"end":end,"lines":end-start+1-omitted.unwrap_or_default(),
                "statements":body.statements,"maxControlNesting":body.deepest,"parameters":parameters,
                "complexity":body.decisions+1,"overload":overload}));
    }

    fn lambda(&mut self, n: &ast::ExprLambda) {
        let start = self.lines.line(n.start());
        let end = self.lines.line(n.end());
        let name = self
            .assigned
            .as_ref()
            .filter(|(at, _)| *at == n.range())
            .map_or("<lambda>", |(_, name)| name)
            .to_string();
        let mut body = Body::default();
        body.visit_expr(&n.body);
        let parameters = n.parameters.as_ref().map_or(0, |args| args.len());
        self.functions.push(
            json!({"file":self.file,"name":self.qualified(&name),"start":start,"definition":start,
                "bodyStart":self.lines.line(n.body.start()),"end":end,"lines":end-start+1,"statements":1,
                "maxControlNesting":0,"parameters":parameters,"complexity":1+body.decisions,"overload":false,
                "lambda":true,"statementLine":self.statement}),
        );
        self.owners.push(name);
        if let Some(args) = &n.parameters {
            self.visit_parameters(args);
        }
        self.visit_expr(&n.body);
        self.owners.pop();
    }
}

fn assigned(statement: &Stmt) -> Option<(ruff_text_size::TextRange, String)> {
    match statement {
        Stmt::Assign(n) if let [Expr::Name(target)] = n.targets.as_slice() => {
            Some((n.value.range(), target.id.to_string()))
        }
        Stmt::AnnAssign(n) if let Expr::Name(target) = &*n.target => {
            n.value.as_ref().map(|v| (v.range(), target.id.to_string()))
        }
        _ => None,
    }
}

impl Metrics<'_> {
    fn defined_function<'a>(&mut self, n: &'a ast::StmtFunctionDef)
    where
        Self: Visitor<'a>,
    {
        self.function(n);
        self.visit_parameters(&n.parameters);
        n.decorator_list.iter().for_each(|d| self.visit_decorator(d));
        if let Some(expr) = &n.returns {
            self.visit_expr(expr);
        }
        self.scope(&n.name, false, &n.body);
    }

    fn defined_class<'a>(&mut self, n: &'a ast::StmtClassDef)
    where
        Self: Visitor<'a>,
    {
        let site = classes::Site {
            name: &self.qualified(&n.name),
            file: self.file,
            start: self.statement,
        };
        self.classes.push(classes::entry(n, &site));
        if let Some(args) = &n.arguments {
            self.visit_arguments(args);
        }
        n.decorator_list.iter().for_each(|d| self.visit_decorator(d));
        self.scope(&n.name, true, &n.body);
    }

    fn scope<'a>(&mut self, name: &str, method: bool, body: &'a [Stmt])
    where
        Self: Visitor<'a>,
    {
        self.owners.push(name.to_string());
        self.method = method;
        self.visit_body(body);
        self.owners.pop();
    }
}

impl<'a> Visitor<'a> for Metrics<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let previous = self.statement;
        self.statement = self.lines.line(stmt.start());
        let method = self.method;
        match stmt {
            Stmt::FunctionDef(n) => self.defined_function(n),
            Stmt::ClassDef(n) => self.defined_class(n),
            _ => {
                self.assigned = assigned(stmt);
                visitor::walk_stmt(self, stmt);
            }
        }
        self.method = method;
        self.statement = previous;
    }

    fn visit_elif_else_clause(&mut self, clause: &'a ast::ElifElseClause) {
        let previous = self.statement;
        if clause.test.is_some() {
            self.statement = self.lines.line(clause.start());
        }
        visitor::walk_elif_else_clause(self, clause);
        self.statement = previous;
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Lambda(n) = expr {
            self.lambda(n);
        } else {
            visitor::walk_expr(self, expr);
        }
    }
}
