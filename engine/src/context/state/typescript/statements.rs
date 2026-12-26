use super::{Lower, ordered};
use crate::context::state::facts::{Body, Step};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;
use std::collections::HashSet;

fn bound(node: Node, out: &mut Vec<String>) {
    match node.kind() {
        "Identifier" => out.extend(node.text("name").map(Cow::into_owned)),
        "Property" => node.node("value").into_iter().for_each(|value| bound(value, out)),
        "AssignmentPattern" => node.node("left").into_iter().for_each(|left| bound(left, out)),
        "TSParameterProperty" => node.node("parameter").into_iter().for_each(|it| bound(it, out)),
        _ => ordered(node)
            .into_iter()
            .filter(|it| !it.is("TSTypeAnnotation"))
            .for_each(|it| bound(it, out)),
    }
}

fn reassigned(node: Node, out: &mut HashSet<String>) {
    let target = match node.kind() {
        "AssignmentExpression" => node.node("left"),
        "UpdateExpression" => node.node("argument"),
        _ => None,
    };
    if let Some(name) = target.filter(|it| it.is("Identifier")).and_then(|it| it.text("name")) {
        out.insert(name.into_owned());
    }
    for child in ordered(node) {
        reassigned(child, out);
    }
}

impl Lower<'_> {
    pub(super) fn body(&mut self, name: String, construction: bool, function: Node) -> Body {
        let line = self.line(function);
        let outer = std::mem::replace(&mut self.method, name.clone());
        reassigned(function, &mut self.unstable);
        let mut scope = Vec::new();
        function
            .nodes("params")
            .into_iter()
            .for_each(|parameter| bound(parameter, &mut scope));
        let parameters = function.nodes("params").len();
        self.scopes.push(scope.into_iter().collect());
        let mut steps = Vec::new();
        if function.is("StaticBlock") {
            function
                .nodes("body")
                .into_iter()
                .for_each(|child| self.statement(child, &mut steps));
        } else if let Some(body) = function.node("body") {
            if body.is("BlockStatement") {
                body.nodes("body")
                    .into_iter()
                    .for_each(|child| self.statement(child, &mut steps));
            } else {
                self.expression(body, &mut steps);
            }
        }
        self.scopes.pop();
        self.method = outer;
        Body {
            name,
            line,
            construction,
            parameters,
            steps,
            ..Body::default()
        }
    }

    pub(super) fn later(&mut self, function: Node, named: Option<String>) {
        let name = named.unwrap_or_else(|| format!("{}$fn@{}", self.method, self.line(function)));
        let body = self.body(name, false, function);
        self.deferred.push(Body { deferred: true, ..body });
    }

    fn block(&mut self, node: Option<Node>) -> Vec<Step> {
        let mut steps = Vec::new();
        if let Some(node) = node {
            self.statement(node, &mut steps);
        }
        steps
    }

    fn declaration(&mut self, node: Node, out: &mut Vec<Step>) {
        for declarator in node.nodes("declarations") {
            let id = declarator.node("id");
            let init = declarator.node("init");
            let function = init.filter(|it| it.kind().ends_with("FunctionExpression"));
            let name = id.and_then(|it| it.text("name")).map(Cow::into_owned);
            match (function, init) {
                (Some(function), _) => self.later(function, name),
                (None, Some(init)) => self.expression(init, out),
                (None, None) => {}
            }
            let mut names = Vec::new();
            if let Some(id) = id {
                bound(id, &mut names);
            }
            if init.is_some_and(|it| it.is("ThisExpression")) && id.is_some_and(|it| it.is("ObjectPattern")) {
                self.shared
                    .extend(names.iter().filter(|it| self.fields.contains(*it)).cloned());
            }
            for name in names {
                let state = self.fields.contains(&name) || self.setters.contains_key(&name);
                if !(self.component && state && self.scopes.len() == 1) {
                    self.declare(&name);
                }
            }
        }
    }

    fn conditional(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(test) = node.node("test") else { return };
        self.expression(test, out);
        let mut then = vec![Step::Assume(self.checks(test, true))];
        then.extend(self.block(node.node("consequent")));
        let mut otherwise = vec![Step::Assume(self.checks(test, false))];
        otherwise.extend(self.block(node.node("alternate")));
        out.push(Step::Branch(then, otherwise));
    }

    fn repeated(&mut self, node: Node, out: &mut Vec<Step>) {
        self.scopes.push(HashSet::new());
        let mut steps = Vec::new();
        for part in ["init", "left", "right", "test", "body", "update"] {
            if let Some(part) = node.node(part) {
                let target = if part.is("BlockStatement") || part.kind().ends_with("Statement") {
                    self.statement(part, &mut steps);
                    continue;
                } else {
                    part
                };
                if target.is("VariableDeclaration") {
                    self.declaration(target, &mut steps);
                } else {
                    self.expression(target, &mut steps);
                }
            }
        }
        self.scopes.pop();
        out.push(Step::Loop(steps));
    }

    fn switch(&mut self, node: Node, out: &mut Vec<Step>) {
        let subject = node.node("discriminant");
        if let Some(it) = subject {
            self.expression(it, out);
        }
        let mut arms: Vec<Vec<Step>> = Vec::new();
        let (mut falling, mut total) = (Vec::new(), false);
        for case in node.nodes("cases") {
            let test = case.node("test");
            total |= test.is_none();
            let assumed = match (subject, test) {
                (Some(subject), Some(test)) => self.case(subject, test),
                _ => Vec::new(),
            };
            let mut steps = Vec::new();
            case.nodes("consequent")
                .into_iter()
                .for_each(|child| self.statement(child, &mut steps));
            falling.push(arms.len());
            arms.push(vec![Step::Assume(assumed)]);
            for &arm in &falling {
                arms[arm].extend(steps.clone());
            }
            if matches!(
                steps.last(),
                Some(Step::Break | Step::Return | Step::Throw | Step::Continue)
            ) {
                falling.clear();
            }
        }
        if !total {
            arms.push(Vec::new());
        }
        out.push(Step::Choice(arms));
    }

    fn attempt(&mut self, node: Node, out: &mut Vec<Step>) {
        let body = self.block(node.node("block"));
        let handlers = node
            .node("handler")
            .map(|handler| {
                self.scopes.push(HashSet::new());
                let mut names = Vec::new();
                handler.node("param").into_iter().for_each(|it| bound(it, &mut names));
                for name in names {
                    self.declare(&name);
                }
                let steps = self.block(handler.node("body"));
                self.scopes.pop();
                steps
            })
            .into_iter()
            .collect();
        let last = self.block(node.node("finalizer"));
        out.push(Step::Try { body, handlers, last });
    }

    pub(super) fn statement(&mut self, node: Node, out: &mut Vec<Step>) {
        match node.kind() {
            "BlockStatement" => {
                self.scopes.push(HashSet::new());
                node.nodes("body")
                    .into_iter()
                    .for_each(|child| self.statement(child, out));
                self.scopes.pop();
            }
            "VariableDeclaration" => self.declaration(node, out),
            "FunctionDeclaration" => {
                let name = node.node("id").and_then(|id| id.text("name")).map(Cow::into_owned);
                self.later(node, name);
            }
            "IfStatement" => self.conditional(node, out),
            "ForStatement" | "ForInStatement" | "ForOfStatement" | "WhileStatement" | "DoWhileStatement" => {
                self.repeated(node, out);
            }
            "SwitchStatement" => self.switch(node, out),
            "LabeledStatement" => {
                let inner = self.block(node.node("body"));
                out.push(Step::Choice(vec![inner]));
            }
            "TryStatement" => self.attempt(node, out),
            "ReturnStatement" | "ThrowStatement" => {
                node.node("argument")
                    .into_iter()
                    .for_each(|it| self.expression(it, out));
                out.push(if node.is("ReturnStatement") {
                    Step::Return
                } else {
                    Step::Throw
                });
            }
            "BreakStatement" => out.push(Step::Break),
            "ContinueStatement" => out.push(Step::Continue),
            "ClassDeclaration" => {}
            _ => self.expression(node, out),
        }
    }
}
