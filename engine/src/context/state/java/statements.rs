use super::Lower;
use crate::context::state::facts::Step;
use crate::engine::source::named_children;
use crate::java::helpers::declarators;
use std::collections::HashMap;
use tree_sitter::Node;

impl Lower<'_> {
    fn block(&mut self, node: Option<Node>) -> Vec<Step> {
        let mut steps = Vec::new();
        node.into_iter().for_each(|node| self.statement(node, &mut steps));
        steps
    }

    fn declaration(&mut self, node: Node, out: &mut Vec<Step>) {
        let declared = node.child_by_field_name("type").map(|it| self.text(it).to_string());
        for declarator in declarators(node) {
            if let Some(value) = declarator.child_by_field_name("value") {
                self.expression(value, out);
            }
            if let Some(name) = declarator.child_by_field_name("name") {
                let name = self.text(name);
                self.declare(name, declared.clone());
            }
        }
    }

    fn conditional(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(condition) = node.child_by_field_name("condition") else {
            return;
        };
        self.expression(condition, out);
        let mut then = vec![Step::Assume(self.checks(condition, true))];
        then.extend(self.block(node.child_by_field_name("consequence")));
        let mut otherwise = vec![Step::Assume(self.checks(condition, false))];
        otherwise.extend(self.block(node.child_by_field_name("alternative")));
        out.push(Step::Branch(then, otherwise));
    }

    fn repeated(&mut self, node: Node, out: &mut Vec<Step>) {
        self.scopes.push(HashMap::new());
        if let Some(initial) = node.child_by_field_name("init") {
            self.statement(initial, out);
        }
        if let Some(value) = node.child_by_field_name("value") {
            self.expression(value, out);
        }
        if let Some(name) = node.child_by_field_name("name") {
            let declared = node.child_by_field_name("type").map(|it| self.text(it).to_string());
            let name = self.text(name);
            self.declare(name, declared);
        }
        let mut steps = Vec::new();
        for part in ["condition", "body", "update"] {
            if let Some(part) = node.child_by_field_name(part) {
                self.statement(part, &mut steps);
            }
        }
        self.scopes.pop();
        out.push(Step::Loop(steps));
    }

    pub(super) fn switch(&mut self, node: Node, out: &mut Vec<Step>) {
        let subject = node.child_by_field_name("condition");
        subject.into_iter().for_each(|value| self.expression(value, out));
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut arms: Vec<Vec<Step>> = Vec::new();
        let (mut falling, mut total) = (Vec::new(), false);
        for group in named_children(body) {
            let labels = named_children(group)
                .into_iter()
                .filter(|child| child.kind() == "switch_label");
            total |= labels.into_iter().any(|label| self.text(label).starts_with("default"));
            let mut steps = Vec::new();
            let assumed = subject.map(|subject| self.case(subject, group));
            for child in named_children(group)
                .into_iter()
                .filter(|child| child.kind() != "switch_label")
            {
                self.statement(child, &mut steps);
            }
            let assumed = Step::Assume(assumed.unwrap_or_default());
            if group.kind() == "switch_rule" {
                steps.insert(0, assumed);
                arms.push(steps);
                continue;
            }
            falling.push(arms.len());
            arms.push(vec![assumed]);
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
        if let Some(resources) = node.child_by_field_name("resources") {
            for resource in named_children(resources) {
                self.expression(resource, out);
            }
        }
        let body = self.block(node.child_by_field_name("body"));
        let (mut handlers, mut last) = (Vec::new(), Vec::new());
        for clause in named_children(node) {
            match clause.kind() {
                "catch_clause" => {
                    self.scopes.push(HashMap::new());
                    let caught = named_children(clause)
                        .into_iter()
                        .find(|it| it.kind() == "catch_formal_parameter");
                    if let Some(name) = caught.and_then(|it| it.child_by_field_name("name")) {
                        let name = self.text(name);
                        self.declare(name, None);
                    }
                    handlers.push(self.block(clause.child_by_field_name("body")));
                    self.scopes.pop();
                }
                "finally_clause" => last = self.block(clause.named_child(0)),
                _ => {}
            }
        }
        out.push(Step::Try { body, handlers, last });
    }

    pub(super) fn statement(&mut self, node: Node, out: &mut Vec<Step>) {
        match node.kind() {
            "block" | "constructor_body" => {
                self.scopes.push(HashMap::new());
                named_children(node)
                    .into_iter()
                    .for_each(|child| self.statement(child, out));
                self.scopes.pop();
            }
            "local_variable_declaration" => self.declaration(node, out),
            "if_statement" => self.conditional(node, out),
            "for_statement" | "enhanced_for_statement" | "while_statement" | "do_statement" => {
                self.repeated(node, out);
            }
            "switch_expression" => self.switch(node, out),
            "synchronized_statement" => {
                named_children(node)
                    .into_iter()
                    .for_each(|child| self.statement(child, out));
            }
            "labeled_statement" => {
                let inner = self.block(named_children(node).into_iter().last());
                out.push(Step::Choice(vec![inner]));
            }
            "try_statement" | "try_with_resources_statement" => self.attempt(node, out),
            "return_statement" | "throw_statement" | "yield_statement" => {
                named_children(node)
                    .into_iter()
                    .for_each(|child| self.expression(child, out));
                out.push(match node.kind() {
                    "return_statement" => Step::Return,
                    "throw_statement" => Step::Throw,
                    _ => Step::Break,
                });
            }
            "break_statement" => out.push(Step::Break),
            "continue_statement" => out.push(Step::Continue),
            "explicit_constructor_invocation" => {
                named_children(node)
                    .into_iter()
                    .for_each(|child| self.expression(child, out));
                let own = self.text(node).starts_with("this").then(|| "<init>".to_string());
                out.push(Step::Call { own, may_throw: true });
            }
            "assert_statement" | "class_declaration" | "line_comment" | "block_comment" => {}
            _ => self.expression(node, out),
        }
    }
}
