use super::{Frame, Machine};
use crate::typescript::stored_secrets::value::{Scope, Value};
use crate::typescript::syntax::{Kind, Node, Pattern, Stmt};

/// Whether a test asks for the environment the code runs in.
fn asks_environment(node: &Node) -> bool {
    match &node.kind {
        Kind::Name(name) => name == "NODE_ENV",
        Kind::Member(object, name) => name == "NODE_ENV" || asks_environment(object),
        Kind::Binary(_, one, other) | Kind::Logical(one, other) => asks_environment(one) || asks_environment(other),
        Kind::Negated(inner) => asks_environment(inner),
        _ => false,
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
        let mut frame = Frame {
            module,
            scope,
            this: None,
            answers: false,
            returned: Vec::new(),
            branches: 0,
            stopped: false,
        };
        let body = &project.modules[module].body;
        for statement in body {
            match statement {
                Stmt::Function(name, function) => {
                    let value = self.closure(function.clone(), &frame);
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
                let value = self.closure(function.clone(), frame);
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
            Stmt::Let(pattern, value) => {
                let value = value.as_ref().map_or(Value::Empty, |node| self.eval(frame, node));
                if let (Pattern::Name(name), Value::Model(model)) = (pattern, &value) {
                    self.rename(model, name);
                    return self.declare(frame.scope, name, Value::Model(self.resolved(model)));
                }
                self.bind(frame, pattern, value);
            }
            Stmt::Expr(node) => {
                self.eval(frame, node);
            }
            Stmt::Return(value) => {
                if let Some(node) = value {
                    let found = match frame.answers {
                        true => self.answer(frame, node),
                        false => self.eval(frame, node),
                    };
                    frame.returned.push(found);
                }
            }
            Stmt::If(test, then, other) => {
                if asks_environment(test) {
                    frame.stopped |= returns(then) || returns(other);
                    return;
                }
                self.eval(frame, test);
                self.branch(frame, then);
                self.branch(frame, other);
            }
            Stmt::Block(inner) => self.run(frame, inner),
            Stmt::Loop(pattern, over, body) => {
                if let Some(over) = over {
                    let list = self.eval(frame, over);
                    let item = self.item(&list);
                    if let Some(pattern) = pattern {
                        self.bind(frame, pattern, item);
                    }
                }
                self.branch(frame, body);
            }
            Stmt::Function(..) => {}
            Stmt::Class(class) => {
                self.declare(frame.scope, &class.name, Value::Class(class.clone(), frame.module));
            }
        }
    }
}
