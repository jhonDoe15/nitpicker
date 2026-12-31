use ruff_python_ast::{
    Decorator, Expr, Stmt, StmtClassDef, StmtFunctionDef,
    statement_visitor::{self, StatementVisitor},
};
use serde_json::{Value, json};
use std::collections::HashSet;

fn decorator_name(decorator: &Decorator) -> Option<&str> {
    let expr = &decorator.expression;
    match if let Expr::Call(call) = expr {
        call.func.as_ref()
    } else {
        expr
    } {
        Expr::Name(name) => Some(name.id.as_str()),
        Expr::Attribute(attr) => Some(attr.attr.as_str()),
        _ => None,
    }
}

pub fn decorated(list: &[Decorator], name: &str) -> bool {
    list.iter().any(|item| decorator_name(item) == Some(name))
}

fn written(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(name) => Some(name.id.to_string()),
        Expr::Attribute(attr) => Some(format!("{}.{}", written(&attr.value)?, attr.attr)),
        Expr::Subscript(sub) => written(&sub.value),
        _ => None,
    }
}

#[derive(Default)]
struct Fields(HashSet<String>);
impl Fields {
    fn target(&mut self, target: &Expr) {
        if let Expr::Attribute(attr) = target
            && matches!(&*attr.value,Expr::Name(n) if n.id=="self")
        {
            self.0.insert(attr.attr.to_string());
        }
    }
}

impl<'a> StatementVisitor<'a> for Fields {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ClassDef(_) => return,
            Stmt::Assign(n) => n.targets.iter().for_each(|target| self.target(target)),
            Stmt::AnnAssign(n) => self.target(&n.target),
            Stmt::AugAssign(n) => self.target(&n.target),
            _ => (),
        }
        statement_visitor::walk_stmt(self, stmt);
    }
}

fn last(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or_default()
}

fn abstract_base(name: &str) -> bool {
    matches!(last(name), "ABC" | "ABCMeta")
}

fn is_abstract(class: &StmtClassDef, bases: &[String]) -> bool {
    bases.iter().any(|base| abstract_base(base))
        || class.keywords().iter().any(|kw| {
            kw.arg.as_deref() == Some("metaclass") && written(&kw.value).as_deref().is_some_and(abstract_base)
        })
}

struct Members {
    fields: Fields,
    methods: usize,
    all_abstract: bool,
}

impl Members {
    fn of(body: &[Stmt]) -> Self {
        let mut members = Self {
            fields: Fields::default(),
            methods: 0,
            all_abstract: true,
        };
        for stmt in body {
            members.add(stmt);
        }
        members
    }

    fn add(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::FunctionDef(method) => self.method(method),
            Stmt::AnnAssign(n)
                if let Expr::Name(target) = &*n.target
                    && written(&n.annotation).is_none_or(|name| last(&name) != "ClassVar") =>
            {
                self.fields.0.insert(target.id.to_string());
            }
            _ => (),
        }
    }

    fn method(&mut self, method: &StmtFunctionDef) {
        self.all_abstract &= decorated(&method.decorator_list, "abstractmethod");
        let counted = method.name.as_str() != "__init__" && !decorated(&method.decorator_list, "overload");
        self.methods += usize::from(counted);
        self.fields.visit_body(&method.body);
    }
}

fn is_record(class: &StmtClassDef, bases: &[String]) -> bool {
    bases.iter().any(|b| matches!(last(b), "TypedDict" | "NamedTuple"))
        || class
            .decorator_list
            .iter()
            .filter_map(decorator_name)
            .any(|d| matches!(d, "dataclass" | "s" | "attrs" | "define" | "frozen" | "mutable"))
}

fn kind(class: &StmtClassDef, bases: &[String], all_abstract: bool) -> &'static str {
    if bases.iter().any(|b| last(b) == "Protocol") {
        "protocol"
    } else if is_record(class, bases) {
        "record"
    } else if all_abstract && is_abstract(class, bases) {
        "interface"
    } else {
        "class"
    }
}

pub struct Site<'a> {
    pub name: &'a str,
    pub file: &'a str,
    pub start: usize,
}

pub fn entry(class: &StmtClassDef, site: &Site) -> Value {
    let bases: Vec<_> = class.bases().iter().filter_map(written).collect();
    let members = Members::of(&class.body);
    let kind = kind(class, &bases, members.all_abstract);
    let count = if matches!(kind, "protocol" | "interface") {
        0
    } else {
        members.fields.0.len()
    };
    json!({"file":site.file,"name":site.name,"start":site.start,"kind":kind,"methods":members.methods,
        "fields":count,"bases":bases})
}
