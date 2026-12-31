use super::{Frame, Machine};
use crate::typescript::stored_secrets::value::{Scope, Value};
use crate::typescript::syntax::{Kind, Node, Pattern, Stmt};

fn asks_environment(node: &Node) -> bool {
    match &node.kind {
        Kind::Name(name) => name == "NODE_ENV",
        Kind::Member(object, name) => name == "NODE_ENV" || asks_environment(object),
        _ => false,
    }
}

/// Which branches of a test never run in production: `(then, other)`.
fn development(node: &Node) -> (bool, bool) {
    match &node.kind {
        Kind::Negated(inner) => {
            let (then, other) = development(inner);
            (other, then)
        }
        Kind::Logical(one, other) => (development(one).0 || development(other).0, false),
        Kind::Binary(operator, one, other) => {
            let (asked, text) = if asks_environment(one) {
                (true, other)
            } else {
                (asks_environment(other), one)
            };
            let Kind::Text(mode) = &text.kind else {
                return (false, false);
            };
            if !asked {
                return (false, false);
            }
            let then = operator.starts_with('=') != (mode == "production");
            (then, !then)
        }
        _ => (false, false),
    }
}

/// The variable that a test such as `if (users.length)` asks for.
fn tested(node: &Node) -> Option<&str> {
    match &node.kind {
        Kind::Name(name) => Some(name),
        Kind::Member(object, name) if name == "length" => tested(object),
        _ => None,
    }
}

fn returns(statements: &[Stmt]) -> bool {
    statements.iter().any(|statement| match statement {
        Stmt::Return(_) => true,
        Stmt::Block(inner) => returns(inner),
        _ => false,
    })
}

impl Machine<'_> {
    pub(super) fn initialise(&mut self, module: usize, scope: Scope) {
        let project = self.project;
        let mut frame = Frame::new(module, scope);
        let body = &project.modules[module].body;
        for statement in body {
            match statement {
                Stmt::Function(name, function) => {
                    let value = frame.closure(function.clone());
                    self.declare(scope, name, value);
                }
                Stmt::Class(class) => {
                    self.declare(scope, &class.name, Value::Class(class.clone(), module));
                }
                _ => {}
            }
        }
        for statement in body {
            if !matches!(statement, Stmt::Function(..)) {
                self.statement(&mut frame, statement);
            }
        }
    }

    pub(super) fn run(&mut self, frame: &mut Frame, statements: &[Stmt]) {
        for statement in statements {
            if let Stmt::Function(name, function) = statement {
                let value = frame.closure(function.clone());
                self.declare(frame.scope, name, value);
            }
        }
        for statement in statements {
            if frame.stopped {
                break;
            }
            self.statement(frame, statement);
        }
    }

    fn branch(&mut self, frame: &mut Frame, statements: &[Stmt]) {
        frame.branches += 1;
        self.run(frame, statements);
        frame.branches -= 1;
    }

    fn statement(&mut self, frame: &mut Frame, statement: &Stmt) {
        match statement {
            Stmt::Let(pattern, value) => self.declared(frame, pattern, value.as_ref()),
            Stmt::Expr(node) => {
                self.eval(frame, node);
            }
            Stmt::Return(value) => self.returned(frame, value.as_ref()),
            Stmt::If(test, then, other) => self.condition(frame, test, (then, other)),
            Stmt::Block(inner) => self.run(frame, inner),
            Stmt::Loop(pattern, over, body) => {
                self.looped(frame, pattern.as_ref(), over.as_ref());
                self.branch(frame, body);
            }
            Stmt::Function(..) => {}
            Stmt::Class(class) => {
                self.declare(frame.scope, &class.name, Value::Class(class.clone(), frame.module));
            }
        }
    }

    fn declared(&mut self, frame: &mut Frame, pattern: &Pattern, value: Option<&Node>) {
        let value = value.map_or(Value::Empty, |node| self.eval(frame, node));
        if let (Pattern::Name(name), Value::Model(model)) = (pattern, &value) {
            self.rename(model, name);
            return self.declare(frame.scope, name, Value::Model(self.resolved(model)));
        }
        self.bind(frame, pattern, value);
    }

    fn returned(&mut self, frame: &mut Frame, value: Option<&Node>) {
        let Some(node) = value else {
            return;
        };
        let found = if frame.answers {
            self.answer(frame, node)
        } else {
            self.eval(frame, node)
        };
        frame.returned.push(found);
    }

    fn condition(&mut self, frame: &mut Frame, test: &Node, (then, other): (&[Stmt], &[Stmt])) {
        let (skip_then, skip_other) = development(test);
        self.eval(frame, test);
        let asked = tested(test).filter(|_| other.is_empty()).map(str::to_string);
        let before = std::mem::replace(&mut frame.tested, asked);
        if !skip_then {
            self.branch(frame, then);
        }
        frame.tested = before;
        if !skip_other {
            self.branch(frame, other);
        }
        frame.stopped |= skip_other && returns(then);
    }

    /// Binds the variable of `for (const x of list)`.
    fn looped(&mut self, frame: &mut Frame, pattern: Option<&Pattern>, over: Option<&Node>) {
        let Some(over) = over else {
            return;
        };
        let list = self.eval(frame, over);
        let item = self.item(&list);
        if let Some(pattern) = pattern {
            self.bind(frame, pattern, item);
        }
    }
}
