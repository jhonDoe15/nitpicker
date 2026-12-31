use ruff_python_ast::{
    Alias, BoolOp, ExceptHandler, Expr, Stmt, StmtTry, StmtWith,
    statement_visitor::{self, StatementVisitor},
    visitor::{self, Visitor},
};
use std::collections::HashSet;

#[derive(Default)]
struct Names {
    ids: HashSet<String>,
    attrs: HashSet<String>,
    environment: bool,
}

impl<'a> Visitor<'a> for Names {
    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Name(n) => {
                self.ids.insert(n.id.to_string());
            }
            Expr::Attribute(a) => {
                self.attrs.insert(a.attr.to_string());
                if let Expr::Name(n) = &*a.value {
                    self.environment |=
                        matches!(n.id.as_str(), "sys" | "platform") || n.id == "os" && a.attr.as_str() == "name";
                }
            }
            _ => (),
        }
        visitor::walk_expr(self, e);
    }
}

fn names(e: &Expr) -> Names {
    let mut names = Names::default();
    names.visit_expr(e);
    names
}

fn environment(e: &Expr, flags: Option<&HashSet<String>>) -> bool {
    let n = names(e);
    n.environment
        || n.ids.iter().chain(&n.attrs).any(|id| {
            let flag = id.trim_start_matches('_');
            matches!(
                id.as_str(),
                "version_info" | "find_spec" | "platform" | "environ" | "getenv"
            ) || flags.is_some_and(|set| {
                set.contains(id)
                    || flag.starts_with(|c: char| c.is_ascii_uppercase())
                        && flag
                            .bytes()
                            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
            })
        })
}

fn error(e: &Expr) -> bool {
    let n = names(e);
    n.ids.iter().chain(&n.attrs).any(|id| {
        matches!(
            id.as_str(),
            "ImportError" | "ModuleNotFoundError" | "Exception" | "BaseException"
        )
    })
}

pub fn catches(ExceptHandler::ExceptHandler(h): &ExceptHandler) -> bool {
    h.type_.as_deref().is_none_or(error)
}

pub fn suppresses(n: &StmtWith) -> bool {
    n.items.iter().any(|item| {
        let Expr::Call(call) = &item.context_expr else {
            return false;
        };
        let n = names(&call.func);
        (n.ids.contains("suppress") || n.attrs.contains("suppress")) && call.arguments.args.iter().any(error)
    })
}

#[derive(Default)]
pub struct Flags {
    types: HashSet<String>,
    modules: HashSet<String>,
    guards: HashSet<String>,
    marker: bool,
}

impl Flags {
    pub fn of(body: &[Stmt]) -> Self {
        let mut flags = Self::default();
        for stmt in body {
            if let Stmt::Assign(a) = stmt
                && matches!(&*a.value,Expr::BooleanLiteral(b) if !b.value)
                && a.targets
                    .iter()
                    .any(|t| matches!(t,Expr::Name(n) if n.id=="TYPE_CHECKING"))
            {
                flags.types.insert("TYPE_CHECKING".into());
            }
            flags.visit_stmt(stmt);
        }
        flags
    }

    fn typing(&self, e: &Expr) -> bool {
        match e {
            Expr::Name(n) => self.types.contains(n.id.as_str()),
            Expr::Attribute(a) => {
                a.attr.as_str() == "TYPE_CHECKING"
                    && matches!(&*a.value,Expr::Name(n) if self.modules.contains(n.id.as_str()))
            }
            Expr::BoolOp(b) if b.op == BoolOp::And => b.values.iter().any(|e| self.typing(e)),
            _ => false,
        }
    }
    pub fn branch(&self, e: &Expr) -> (bool, bool, bool) {
        if self.typing(e) {
            (true, false, false)
        } else if let Expr::UnaryOp(n) = e
            && n.op == ruff_python_ast::UnaryOp::Not
            && self.typing(&n.operand)
        {
            (false, true, false)
        } else {
            (false, false, environment(e, Some(&self.guards)))
        }
    }

    fn assignment(&mut self, targets: &[Expr], value: &Expr) {
        if self.marker && value.is_literal_expr() || environment(value, None) {
            self.guards.extend(targets.iter().flat_map(|t| names(t).ids));
        }
    }
}

impl Flags {
    fn import(&mut self, statement: &Stmt, module: Option<&str>, alias: &Alias) {
        let bound = alias.asname.as_ref().unwrap_or(&alias.name).to_string();
        if self.marker {
            self.guards.insert(bound.split('.').next().unwrap_or_default().into());
        }
        let name = alias.name.as_str();
        if matches!(module, Some("typing" | "typing_extensions")) && name == "TYPE_CHECKING" {
            self.types.insert(bound);
        } else if statement.is_import_stmt() && matches!(name, "typing" | "typing_extensions") {
            self.modules.insert(bound);
        }
    }

    fn attempt<'a>(&mut self, t: &'a StmtTry)
    where
        Self: StatementVisitor<'a>,
    {
        let previous = self.marker;
        self.marker = true;
        self.visit_body(&t.body);
        self.visit_body(&t.orelse);
        self.marker = previous;
        t.handlers.iter().for_each(|h| self.visit_except_handler(h));
        self.visit_body(&t.finalbody);
    }
}

impl<'a> StatementVisitor<'a> for Flags {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Try(t) if t.handlers.iter().any(catches) => return self.attempt(t),
            Stmt::Assign(n) => self.assignment(&n.targets, &n.value),
            Stmt::AnnAssign(n) if let Some(v) = &n.value => self.assignment(std::slice::from_ref(&n.target), v),
            _ => (),
        }
        if let Some((_, module, aliases)) = super::parts(s) {
            for a in aliases {
                self.import(s, module, a);
            }
        }
        statement_visitor::walk_stmt(self, s);
    }
}
