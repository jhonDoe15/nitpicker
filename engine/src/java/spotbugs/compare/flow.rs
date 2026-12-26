//! Statements: values that meet after branches and loops, and the members of classes declared inside a method.
use super::values::Walk;
use crate::engine::source::{children, named_children};
use tree_sitter::Node;

const CLASSES: &[&str] = &[
    "class_declaration",
    "record_declaration",
    "enum_declaration",
    "interface_declaration",
    "local_class_declaration",
];

impl<'a> Walk<'_, 'a> {
    fn branch(&mut self, node: Option<Node<'a>>) -> (bool, super::values::Env) {
        let before = self.env.clone();
        let completes = node.is_none_or(|node| self.statement(node));
        (completes, std::mem::replace(&mut self.env, before))
    }

    fn join(&mut self, paths: Vec<(bool, super::values::Env)>) {
        let mut open = paths.into_iter().filter(|path| path.0).map(|path| path.1);
        let Some(first) = open.next() else { return };
        self.env = first;
        for other in open {
            self.merge(other);
        }
    }

    /// Walks a statement; whether it can complete normally.
    pub fn statement(&mut self, node: Node<'a>) -> bool {
        let part = |field: &str| node.child_by_field_name(field);
        match node.kind() {
            "block" | "constructor_body" | "switch_block_statement_group" => self.block(node),
            "local_variable_declaration" => {
                self.locals(node);
                true
            }
            "if_statement" => {
                if let Some(condition) = part("condition") {
                    self.eval(condition);
                }
                let then = self.branch(part("consequence"));
                let otherwise = self.branch(part("alternative"));
                let completes = then.0 || otherwise.0;
                self.join(vec![then, otherwise]);
                completes
            }
            "while_statement" | "do_statement" => {
                self.while_loop(node);
                true
            }
            "for_statement" | "enhanced_for_statement" => {
                self.for_loop(node);
                true
            }
            "switch_statement" => {
                self.switch(node);
                true
            }
            "try_statement" | "try_with_resources_statement" => self.attempt(node),
            "synchronized_statement" => {
                let mut locks = named_children(node);
                locks.retain(|child| child.kind() == "parenthesized_expression");
                self.eval_all(&locks);
                self.env.loads.clear();
                let completes = part("body").is_none_or(|body| self.statement(body));
                self.env.loads.clear();
                completes
            }
            "labeled_statement" => named_children(node)
                .into_iter()
                .filter(|child| child.kind() != "identifier")
                .fold(true, |_, inner| self.statement(inner)),
            "return_statement" | "throw_statement" | "yield_statement" => {
                self.eval_all(&named_children(node));
                false
            }
            "break_statement" | "continue_statement" => false,
            "assert_statement" => {
                let before = self.env.clone();
                self.eval_all(&named_children(node));
                self.env = before;
                true
            }
            "expression_statement" | "explicit_constructor_invocation" => {
                self.eval_all(&named_children(node));
                true
            }
            kind if CLASSES.contains(&kind) => {
                if let Some(body) = part("body") {
                    self.class_body(body);
                }
                true
            }
            ";" | "empty_statement" => true,
            _ => {
                self.eval(node);
                true
            }
        }
    }

    fn eval_all(&mut self, nodes: &[Node<'a>]) {
        for node in nodes {
            self.eval(*node);
        }
    }

    fn block(&mut self, node: Node<'a>) -> bool {
        let mark = self.env.locals.len();
        let mut completes = true;
        for statement in named_children(node) {
            if !statement.kind().ends_with("comment") && statement.kind() != "switch_label" {
                completes = self.statement(statement);
            }
        }
        self.env.locals.truncate(mark);
        completes
    }

    fn locals(&mut self, declaration: Node<'a>) {
        let context = self.context;
        let written = declaration.child_by_field_name("type");
        let written = written.filter(|kind| context.text(*kind) != "var");
        let declared = written.and_then(|kind| context.resolver.type_node(kind));
        for declarator in crate::java::helpers::declarators(declaration) {
            let Some(name) = declarator.child_by_field_name("name") else {
                continue;
            };
            let (value, kind) = match declarator.child_by_field_name("value") {
                Some(value) => {
                    let found = self.eval(value);
                    self.boxed(found, declared.as_ref())
                }
                None => self.plain(declared.clone()),
            };
            let kind = kind.or_else(|| declared.clone());
            self.declare(context.text(name), (value, kind), declared.clone());
        }
    }

    fn while_loop(&mut self, node: Node<'a>) {
        let part = |field: &str| node.child_by_field_name(field);
        let condition = part("condition").unwrap_or(node);
        let is_tested_first = node.kind() == "while_statement";
        let kinded = self.loop_head(node);
        self.settle(&kinded, |walk| {
            if is_tested_first {
                walk.eval(condition);
            }
            if let Some(body) = part("body") {
                walk.statement(body);
            }
            if !is_tested_first {
                walk.eval(condition);
            }
        });
        if is_tested_first {
            self.eval(condition);
            let after = self.env.clone();
            self.branch(part("body"));
            self.env = after;
            return;
        }
        let (completes, end) = self.branch(part("body"));
        if completes {
            self.env = end;
            self.eval(condition);
        }
    }

    fn for_loop(&mut self, node: Node<'a>) {
        let part = |field: &str| node.child_by_field_name(field);
        let mark = self.env.locals.len();
        for init in in_field(node, "init") {
            self.statement(init);
        }
        if let Some(value) = part("value") {
            self.eval(value);
        }
        let kinded = self.loop_head(node);
        let updates = in_field(node, "update");
        self.settle(&kinded, |walk| {
            if let Some(condition) = part("condition") {
                walk.eval(condition);
            }
            walk.declare_each(node);
            if let Some(body) = part("body") {
                walk.statement(body);
            }
            walk.eval_all(&updates);
        });
        self.declare_each(node);
        let after = self.env.clone();
        if let Some(condition) = part("condition") {
            self.eval(condition);
        }
        self.branch(part("body"));
        self.eval_all(&updates);
        self.env = after;
        self.env.locals.truncate(mark);
    }

    /// Declares the variable an enhanced `for` gives each element to.
    fn declare_each(&mut self, node: Node<'a>) {
        let name = node.child_by_field_name("name");
        if let Some(name) = name.filter(|_| node.kind() == "enhanced_for_statement") {
            let written = node.child_by_field_name("type");
            let declared = written.and_then(|kind| self.context.resolver.type_node(kind));
            let value = self.plain(declared.clone());
            self.declare(self.context.text(name), value, declared);
        }
    }

    pub fn switch(&mut self, node: Node<'a>) {
        if let Some(condition) = node.child_by_field_name("condition") {
            self.eval(condition);
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut paths = vec![(true, self.env.clone())];
        for group in named_children(body) {
            let before = self.env.clone();
            let completes = match group.kind() {
                "switch_rule" => named_children(group)
                    .into_iter()
                    .filter(|child| child.kind() != "switch_label")
                    .fold(true, |_, child| self.statement(child)),
                _ => self.statement(group),
            };
            paths.push((
                completes || group.kind() == "switch_rule",
                std::mem::replace(&mut self.env, before),
            ));
        }
        self.join(paths);
    }

    fn attempt(&mut self, node: Node<'a>) -> bool {
        let mark = self.env.locals.len();
        if let Some(resources) = node.child_by_field_name("resources") {
            for resource in named_children(resources) {
                let value = resource.child_by_field_name("value").map(|value| self.eval(value));
                if let (Some(name), Some(value)) = (resource.child_by_field_name("name"), value) {
                    self.declare(self.context.text(name), value, None);
                }
            }
        }
        let mut entry = self.env.clone();
        let body = node.child_by_field_name("body");
        let tried = self.branch(body);
        let before = std::mem::replace(&mut self.env, entry.clone());
        if let Some(body) = body {
            self.loop_head(body);
            entry = std::mem::replace(&mut self.env, before);
        }
        let mut paths = vec![tried];
        let mut finally = None;
        for clause in named_children(node) {
            match clause.kind() {
                "catch_clause" => {
                    let before = std::mem::replace(&mut self.env, entry.clone());
                    let parameter = children(clause)
                        .into_iter()
                        .find(|child| child.kind() == "catch_formal_parameter");
                    if let Some(name) = parameter.and_then(|parameter| parameter.child_by_field_name("name")) {
                        let value = self.plain(None);
                        self.declare(self.context.text(name), value, None);
                    }
                    let completes = clause
                        .child_by_field_name("body")
                        .is_none_or(|body| self.statement(body));
                    paths.push((completes, std::mem::replace(&mut self.env, before)));
                }
                "finally_clause" => finally = named_children(clause).into_iter().find(|child| child.kind() == "block"),
                _ => {}
            }
        }
        let completes = paths.iter().any(|path| path.0);
        self.join(paths);
        self.env.locals.truncate(mark);
        let finished = finally.is_none_or(|block| self.statement(block));
        completes && finished
    }
}

fn child_index(node: Node, child: Node) -> u32 {
    children(node)
        .iter()
        .position(|candidate| candidate.id() == child.id())
        .unwrap_or_default() as u32
}

/// The children of the node that stand in the field.
fn in_field<'t>(node: Node<'t>, field: &str) -> Vec<Node<'t>> {
    let mut found = children(node);
    found.retain(|child| node.field_name_for_child(child_index(node, *child)) == Some(field));
    found
}
