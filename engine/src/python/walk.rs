//! Breadth-first AST walk matching CPython's `ast.walk(module)` visitation order.
use ruff_python_ast::{
    Arguments, Comprehension, ElifElseClause, ExceptHandler, Expr, FStringPartRef, InterpolatedElement,
    InterpolatedStringElement, Keyword, MappingPatternItem, MatchCase, ModModule, ParameterWithDefault, Parameters,
    Pattern, PatternArguments, PatternKeyword, PatternOrKeyword, Stmt, TypeParam, WithItem,
};
use ruff_text_size::TextRange;
use std::collections::VecDeque;

/// A node yielded during breadth-first traversal of a Python module.
pub enum WalkNode<'a> {
    Stmt(&'a Stmt),
    Expr(&'a Expr),
    StringPiece(&'a str, TextRange),
    Elif(&'a ElifElseClause, &'a [ElifElseClause]),
    ExceptHandler(&'a ExceptHandler),
    MatchCase(&'a MatchCase),
    Pattern(&'a Pattern),
    Parameters(&'a Parameters),
    Parameter(&'a ParameterWithDefault),
    Keyword(&'a Keyword),
    Comprehension(&'a Comprehension),
    WithItem(&'a WithItem),
    FormattedValue(&'a InterpolatedElement),
    FormatSpec(&'a ruff_python_ast::InterpolatedStringFormatSpec),
    TypeParam(&'a TypeParam),
    PatternKeyword(&'a PatternKeyword),
}

pub fn bfs<'a>(module: &'a ModModule, mut visit: impl FnMut(&WalkNode<'a>)) {
    let mut queue: VecDeque<WalkNode<'a>> = VecDeque::new();
    for stmt in &module.body {
        queue.push_back(WalkNode::Stmt(stmt));
    }
    while let Some(node) = queue.pop_front() {
        visit(&node);
        enqueue_children(&node, &mut queue);
    }
}

fn push_stmts<'a>(stmts: &'a [Stmt], queue: &mut VecDeque<WalkNode<'a>>) {
    for stmt in stmts {
        queue.push_back(WalkNode::Stmt(stmt));
    }
}

fn push_exprs<'a>(exprs: &'a [Expr], queue: &mut VecDeque<WalkNode<'a>>) {
    for expr in exprs {
        queue.push_back(WalkNode::Expr(expr));
    }
}

fn push_opt_expr<'a>(expr: Option<&'a Expr>, queue: &mut VecDeque<WalkNode<'a>>) {
    if let Some(expr) = expr {
        queue.push_back(WalkNode::Expr(expr));
    }
}

fn push_arguments<'a>(args: &'a Arguments, queue: &mut VecDeque<WalkNode<'a>>) {
    push_exprs(&args.args, queue);
    for kw in &args.keywords {
        queue.push_back(WalkNode::Keyword(kw));
    }
}

fn push_type_params<'a>(params: Option<&'a ruff_python_ast::TypeParams>, queue: &mut VecDeque<WalkNode<'a>>) {
    if let Some(params) = params {
        for tp in &params.type_params {
            queue.push_back(WalkNode::TypeParam(tp));
        }
    }
}

fn push_elif_else<'a>(clauses: &'a [ElifElseClause], queue: &mut VecDeque<WalkNode<'a>>) {
    if let Some((first, tail)) = clauses.split_first() {
        if first.test.is_some() {
            queue.push_back(WalkNode::Elif(first, tail));
        } else {
            push_stmts(&first.body, queue);
        }
    }
}

fn push_pattern_args<'a>(args: &'a PatternArguments, queue: &mut VecDeque<WalkNode<'a>>) {
    for item in &args.items {
        if let PatternOrKeyword::Pattern(p) = item {
            queue.push_back(WalkNode::Pattern(p));
        }
    }
    for item in &args.items {
        if let PatternOrKeyword::Keyword(k) = item {
            queue.push_back(WalkNode::PatternKeyword(k));
        }
    }
}

fn enqueue_children<'a>(node: &WalkNode<'a>, queue: &mut VecDeque<WalkNode<'a>>) {
    match node {
        WalkNode::Stmt(stmt) => enqueue_stmt(stmt, queue),
        WalkNode::Expr(expr) => enqueue_expr(expr, queue),
        WalkNode::StringPiece(_, _) => {}
        WalkNode::Elif(clause, tail) => {
            if let Some(test) = &clause.test {
                queue.push_back(WalkNode::Expr(test));
            }
            push_stmts(&clause.body, queue);
            push_elif_else(tail, queue);
        }
        WalkNode::ExceptHandler(ExceptHandler::ExceptHandler(h)) => {
            push_opt_expr(h.type_.as_deref(), queue);
            push_stmts(&h.body, queue);
        }
        WalkNode::MatchCase(c) => {
            queue.push_back(WalkNode::Pattern(&c.pattern));
            push_opt_expr(c.guard.as_deref(), queue);
            push_stmts(&c.body, queue);
        }
        WalkNode::Pattern(p) => enqueue_pattern(p, queue),
        WalkNode::Parameters(p) => {
            for param in &p.posonlyargs {
                queue.push_back(WalkNode::Parameter(param));
            }
            for param in &p.args {
                queue.push_back(WalkNode::Parameter(param));
            }
            if let Some(vararg) = &p.vararg {
                push_opt_expr(vararg.annotation.as_deref(), queue);
            }
            for param in &p.kwonlyargs {
                queue.push_back(WalkNode::Parameter(param));
            }
            for param in &p.kwonlyargs {
                push_opt_expr(param.default.as_deref(), queue);
            }
            if let Some(kwarg) = &p.kwarg {
                push_opt_expr(kwarg.annotation.as_deref(), queue);
            }
            for param in p.posonlyargs.iter().chain(&p.args) {
                push_opt_expr(param.default.as_deref(), queue);
            }
        }
        WalkNode::Parameter(p) => {
            push_opt_expr(p.parameter.annotation.as_deref(), queue);
        }
        WalkNode::Keyword(kw) => {
            queue.push_back(WalkNode::Expr(&kw.value));
        }
        WalkNode::Comprehension(c) => {
            queue.push_back(WalkNode::Expr(&c.target));
            queue.push_back(WalkNode::Expr(&c.iter));
            push_exprs(&c.ifs, queue);
        }
        WalkNode::WithItem(w) => {
            queue.push_back(WalkNode::Expr(&w.context_expr));
            push_opt_expr(w.optional_vars.as_deref(), queue);
        }
        WalkNode::FormattedValue(fv) => {
            queue.push_back(WalkNode::Expr(&fv.expression));
            if let Some(spec) = &fv.format_spec {
                queue.push_back(WalkNode::FormatSpec(spec));
            }
        }
        WalkNode::FormatSpec(spec) => {
            for el in spec.elements.iter() {
                match el {
                    InterpolatedStringElement::Literal(l) => {
                        queue.push_back(WalkNode::StringPiece(&l.value, l.range));
                    }
                    InterpolatedStringElement::Interpolation(fv) => {
                        queue.push_back(WalkNode::FormattedValue(fv));
                    }
                }
            }
        }
        WalkNode::TypeParam(tp) => match tp {
            TypeParam::TypeVar(tv) => {
                push_opt_expr(tv.bound.as_deref(), queue);
                push_opt_expr(tv.default.as_deref(), queue);
            }
            TypeParam::ParamSpec(ps) => {
                push_opt_expr(ps.default.as_deref(), queue);
            }
            TypeParam::TypeVarTuple(tvt) => {
                push_opt_expr(tvt.default.as_deref(), queue);
            }
        },
        WalkNode::PatternKeyword(k) => {
            queue.push_back(WalkNode::Pattern(&k.pattern));
        }
    }
}

fn enqueue_stmt<'a>(stmt: &'a Stmt, queue: &mut VecDeque<WalkNode<'a>>) {
    match stmt {
        Stmt::FunctionDef(f) => {
            queue.push_back(WalkNode::Parameters(&f.parameters));
            push_stmts(&f.body, queue);
            for d in &f.decorator_list {
                queue.push_back(WalkNode::Expr(&d.expression));
            }
            push_opt_expr(f.returns.as_deref(), queue);
            push_type_params(f.type_params.as_deref(), queue);
        }
        Stmt::ClassDef(c) => {
            if let Some(args) = &c.arguments {
                push_arguments(args, queue);
            }
            push_stmts(&c.body, queue);
            for d in &c.decorator_list {
                queue.push_back(WalkNode::Expr(&d.expression));
            }
            push_type_params(c.type_params.as_deref(), queue);
        }
        Stmt::Return(r) => push_opt_expr(r.value.as_deref(), queue),
        Stmt::Delete(d) => push_exprs(&d.targets, queue),
        Stmt::Assign(a) => {
            push_exprs(&a.targets, queue);
            queue.push_back(WalkNode::Expr(&a.value));
        }
        Stmt::TypeAlias(ta) => {
            queue.push_back(WalkNode::Expr(&ta.name));
            push_type_params(ta.type_params.as_deref(), queue);
            queue.push_back(WalkNode::Expr(&ta.value));
        }
        Stmt::AugAssign(a) => {
            queue.push_back(WalkNode::Expr(&a.target));
            queue.push_back(WalkNode::Expr(&a.value));
        }
        Stmt::AnnAssign(a) => {
            queue.push_back(WalkNode::Expr(&a.target));
            queue.push_back(WalkNode::Expr(&a.annotation));
            push_opt_expr(a.value.as_deref(), queue);
        }
        Stmt::For(f) => {
            queue.push_back(WalkNode::Expr(&f.target));
            queue.push_back(WalkNode::Expr(&f.iter));
            push_stmts(&f.body, queue);
            push_stmts(&f.orelse, queue);
        }
        Stmt::While(w) => {
            queue.push_back(WalkNode::Expr(&w.test));
            push_stmts(&w.body, queue);
            push_stmts(&w.orelse, queue);
        }
        Stmt::If(i) => {
            queue.push_back(WalkNode::Expr(&i.test));
            push_stmts(&i.body, queue);
            push_elif_else(&i.elif_else_clauses, queue);
        }
        Stmt::With(w) => {
            for item in &w.items {
                queue.push_back(WalkNode::WithItem(item));
            }
            push_stmts(&w.body, queue);
        }
        Stmt::Match(m) => {
            queue.push_back(WalkNode::Expr(&m.subject));
            for case in &m.cases {
                queue.push_back(WalkNode::MatchCase(case));
            }
        }
        Stmt::Raise(r) => {
            push_opt_expr(r.exc.as_deref(), queue);
            push_opt_expr(r.cause.as_deref(), queue);
        }
        Stmt::Try(t) => {
            push_stmts(&t.body, queue);
            for h in &t.handlers {
                queue.push_back(WalkNode::ExceptHandler(h));
            }
            push_stmts(&t.orelse, queue);
            push_stmts(&t.finalbody, queue);
        }
        Stmt::Assert(a) => {
            queue.push_back(WalkNode::Expr(&a.test));
            push_opt_expr(a.msg.as_deref(), queue);
        }
        Stmt::Expr(e) => queue.push_back(WalkNode::Expr(&e.value)),
        Stmt::Import(_)
        | Stmt::ImportFrom(_)
        | Stmt::Global(_)
        | Stmt::Nonlocal(_)
        | Stmt::Pass(_)
        | Stmt::Break(_)
        | Stmt::Continue(_)
        | Stmt::IpyEscapeCommand(_) => {}
    }
}

fn enqueue_expr<'a>(expr: &'a Expr, queue: &mut VecDeque<WalkNode<'a>>) {
    match expr {
        Expr::BoolOp(b) => push_exprs(&b.values, queue),
        Expr::Named(n) => {
            queue.push_back(WalkNode::Expr(&n.target));
            queue.push_back(WalkNode::Expr(&n.value));
        }
        Expr::BinOp(b) => {
            queue.push_back(WalkNode::Expr(&b.left));
            queue.push_back(WalkNode::Expr(&b.right));
        }
        Expr::UnaryOp(u) => queue.push_back(WalkNode::Expr(&u.operand)),
        Expr::Lambda(l) => {
            if let Some(params) = &l.parameters {
                queue.push_back(WalkNode::Parameters(params));
            }
            queue.push_back(WalkNode::Expr(&l.body));
        }
        Expr::If(i) => {
            queue.push_back(WalkNode::Expr(&i.test));
            queue.push_back(WalkNode::Expr(&i.body));
            queue.push_back(WalkNode::Expr(&i.orelse));
        }
        Expr::Dict(d) => {
            for item in &d.items {
                push_opt_expr(item.key.as_ref(), queue);
            }
            for item in &d.items {
                queue.push_back(WalkNode::Expr(&item.value));
            }
        }
        Expr::Set(s) => push_exprs(&s.elts, queue),
        Expr::ListComp(c) => {
            queue.push_back(WalkNode::Expr(&c.elt));
            for g in &c.generators {
                queue.push_back(WalkNode::Comprehension(g));
            }
        }
        Expr::SetComp(c) => {
            queue.push_back(WalkNode::Expr(&c.elt));
            for g in &c.generators {
                queue.push_back(WalkNode::Comprehension(g));
            }
        }
        Expr::DictComp(c) => {
            push_opt_expr(c.key.as_deref(), queue);
            queue.push_back(WalkNode::Expr(&c.value));
            for g in &c.generators {
                queue.push_back(WalkNode::Comprehension(g));
            }
        }
        Expr::Generator(c) => {
            queue.push_back(WalkNode::Expr(&c.elt));
            for g in &c.generators {
                queue.push_back(WalkNode::Comprehension(g));
            }
        }
        Expr::Await(a) => queue.push_back(WalkNode::Expr(&a.value)),
        Expr::Yield(y) => push_opt_expr(y.value.as_deref(), queue),
        Expr::YieldFrom(y) => queue.push_back(WalkNode::Expr(&y.value)),
        Expr::Compare(c) => {
            for op in &c.operands {
                queue.push_back(WalkNode::Expr(op));
            }
        }
        Expr::Call(c) => {
            queue.push_back(WalkNode::Expr(&c.func));
            push_arguments(&c.arguments, queue);
        }
        Expr::FString(f) => {
            for part in f.value.iter() {
                match part {
                    FStringPartRef::Literal(l) => {
                        queue.push_back(WalkNode::StringPiece(&l.value, l.range));
                    }
                    FStringPartRef::FString(fs) => {
                        for el in fs.elements.iter() {
                            match el {
                                InterpolatedStringElement::Literal(l) => {
                                    queue.push_back(WalkNode::StringPiece(&l.value, l.range));
                                }
                                InterpolatedStringElement::Interpolation(fv) => {
                                    queue.push_back(WalkNode::FormattedValue(fv));
                                }
                            }
                        }
                    }
                }
            }
        }
        Expr::TString(t) => {
            for ts in t.value.iter() {
                for el in ts.elements.iter() {
                    if let InterpolatedStringElement::Interpolation(fv) = el {
                        queue.push_back(WalkNode::FormattedValue(fv));
                    }
                }
            }
        }
        Expr::Attribute(a) => queue.push_back(WalkNode::Expr(&a.value)),
        Expr::Subscript(s) => {
            queue.push_back(WalkNode::Expr(&s.value));
            queue.push_back(WalkNode::Expr(&s.slice));
        }
        Expr::Starred(s) => queue.push_back(WalkNode::Expr(&s.value)),
        Expr::List(l) => push_exprs(&l.elts, queue),
        Expr::Tuple(t) => push_exprs(&t.elts, queue),
        Expr::Slice(s) => {
            push_opt_expr(s.lower.as_deref(), queue);
            push_opt_expr(s.upper.as_deref(), queue);
            push_opt_expr(s.step.as_deref(), queue);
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

fn enqueue_pattern<'a>(pattern: &'a Pattern, queue: &mut VecDeque<WalkNode<'a>>) {
    match pattern {
        Pattern::MatchValue(v) => queue.push_back(WalkNode::Expr(&v.value)),
        Pattern::MatchSequence(s) => {
            for p in &s.patterns {
                queue.push_back(WalkNode::Pattern(p));
            }
        }
        Pattern::MatchMapping(m) => {
            for item in &m.items {
                if let MappingPatternItem::KeyPatternPair { key, .. } = item {
                    queue.push_back(WalkNode::Expr(key));
                }
            }
            for item in &m.items {
                if let MappingPatternItem::KeyPatternPair { pattern, .. } = item {
                    queue.push_back(WalkNode::Pattern(pattern));
                }
            }
        }
        Pattern::MatchClass(c) => {
            queue.push_back(WalkNode::Expr(&c.cls));
            push_pattern_args(&c.arguments, queue);
        }
        Pattern::MatchAs(a) => {
            if let Some(p) = &a.pattern {
                queue.push_back(WalkNode::Pattern(p));
            }
        }
        Pattern::MatchOr(o) => {
            for p in &o.patterns {
                queue.push_back(WalkNode::Pattern(p));
            }
        }
        Pattern::MatchSingleton(_) | Pattern::MatchStar(_) => {}
    }
}
