use ruff_python_ast::{
    Decorator, Expr, Stmt, StmtClassDef,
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
            Stmt::Assign(n) => {
                for target in &n.targets {
                    self.target(target)
                }
            }
            Stmt::AnnAssign(n) => self.target(&n.target),
            Stmt::AugAssign(n) => self.target(&n.target),
            _ => (),
        }
        statement_visitor::walk_stmt(self, stmt)
    }
}

fn last(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or_default()
}

fn abstract_base(name: &str) -> bool {
    matches!(last(name), "ABC" | "ABCMeta")
}

pub fn entry(class: &StmtClassDef, name: &str, file: &str, start: usize) -> Value {
    let bases: Vec<_> = class.bases().iter().filter_map(written).collect();
    let abstract_class = bases.iter().any(|base| abstract_base(base))
        || class.keywords().iter().any(|kw| {
            kw.arg.as_deref() == Some("metaclass") && written(&kw.value).as_deref().is_some_and(abstract_base)
        });
    let mut fields = Fields::default();
    let mut methods = 0;
    let mut all_abstract = true;
    for stmt in &class.body {
        match stmt {
            Stmt::FunctionDef(method) => {
                all_abstract &= decorated(&method.decorator_list, "abstractmethod");
                if method.name.as_str() != "__init__" && !decorated(&method.decorator_list, "overload") {
                    methods += 1
                }
                fields.visit_body(&method.body);
            }
            Stmt::AnnAssign(n)
                if let Expr::Name(target) = &*n.target
                    && !written(&n.annotation).is_some_and(|name| last(&name) == "ClassVar") =>
            {
                fields.0.insert(target.id.to_string());
            }
            _ => (),
        }
    }
    let record = class
        .decorator_list
        .iter()
        .filter_map(decorator_name)
        .any(|d| matches!(d, "dataclass" | "s" | "attrs" | "define" | "frozen" | "mutable"));
    let kind = if bases.iter().any(|b| last(b) == "Protocol") {
        "protocol"
    } else if record || bases.iter().any(|b| matches!(last(b), "TypedDict" | "NamedTuple")) {
        "record"
    } else if abstract_class && all_abstract {
        "interface"
    } else {
        "class"
    };
    let count = if matches!(kind, "protocol" | "interface") {
        0
    } else {
        fields.0.len()
    };
    json!({"file":file,"name":name,"start":start,"kind":kind,"methods":methods,"fields":count,"bases":bases})
}
