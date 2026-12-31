//! Statements and switch cases.
use super::super::{Id, Kind, Variable};
use super::{Lower, flavor, parts};
use crate::engine::source::children;
use tree_sitter::Node;

impl<'t> Lower<'_, 't> {
    /// A block, a constructor body or a switch rule's block: `;` is a statement, as in javac.
    pub(super) fn block(&mut self, node: Node<'t>) -> Id {
        let all = self.statements(children(node));
        self.push(node, Kind::Block(all))
    }

    fn statements(&mut self, nodes: Vec<Node<'t>>) -> Vec<Id> {
        let mut all = Vec::new();
        for node in nodes {
            match node.kind() {
                "{" | "}" | ":" | "switch_label" | "line_comment" | "block_comment" => {}
                ";" => all.push(self.push(node, Kind::Empty)),
                "local_variable_declaration" => all.extend(self.variables(node)),
                _ => all.push(self.statement(node)),
            }
        }
        all
    }

    fn optional(&mut self, node: Option<Node<'t>>) -> Option<Id> {
        node.map(|node| self.statement(node))
    }

    fn required(&mut self, node: Node<'t>, field: &str) -> Id {
        match node.child_by_field_name(field) {
            Some(child) => self.statement(child),
            None => self.push(node, Kind::Empty),
        }
    }

    pub(super) fn statement(&mut self, node: Node<'t>) -> Id {
        let kind = match node.kind() {
            "block" | "constructor_body" => return self.block(node),
            ";" => Kind::Empty,
            "expression_statement" => match parts(node).first() {
                Some(only) if only.kind() == "switch_expression" => return self.switch(*only),
                Some(only) => Kind::Statement(self.expression(*only)),
                None => Kind::Empty,
            },
            "explicit_constructor_invocation" => Kind::Statement(self.expression(node)),
            "switch_expression" => return self.switch(node),
            "local_variable_declaration" => Kind::Other(self.variables(node)),
            "return_statement" => Kind::Return(parts(node).first().map(|value| self.expression(*value))),
            "throw_statement" => Kind::Throw(self.only(node)),
            "yield_statement" => Kind::Yield(self.only(node)),
            "break_statement" => Kind::Break,
            "if_statement" => {
                let condition = self.required(node, "condition");
                let then = self.required(node, "consequence");
                let otherwise = self.optional(node.child_by_field_name("alternative"));
                Kind::If(condition, then, otherwise)
            }
            "while_statement" => Kind::While(self.required(node, "condition"), self.required(node, "body")),
            "do_statement" => Kind::DoWhile(self.required(node, "body"), self.required(node, "condition")),
            "for_statement" => return self.for_loop(node),
            "enhanced_for_statement" => {
                let variable = self.parameter(node);
                if let Kind::Variable(variable) = &mut self.ast.nodes[variable as usize].kind {
                    variable.init = None;
                }
                Kind::ForEach(variable, self.required(node, "value"), self.required(node, "body"))
            }
            "try_statement" | "try_with_resources_statement" => return self.try_statement(node),
            kind if flavor(kind).is_some() => return self.class(node),
            "synchronized_statement" | "assert_statement" | "labeled_statement" | "continue_statement" => {
                let mut label = matches!(node.kind(), "labeled_statement" | "continue_statement");
                let inner = parts(node)
                    .into_iter()
                    .filter(|part| !(part.kind() == "identifier" && std::mem::take(&mut label)));
                Kind::Other(inner.map(|part| self.statement(part)).collect())
            }
            _ => return self.expression(node),
        };
        self.push(node, kind)
    }

    fn only(&mut self, node: Node<'t>) -> Id {
        match parts(node).first() {
            Some(only) => self.expression(*only),
            None => self.push(node, Kind::Empty),
        }
    }

    fn for_loop(&mut self, node: Node<'t>) -> Id {
        let (mut init, mut update) = (Vec::new(), Vec::new());
        let mut cursor = node.walk();
        let initial: Vec<Node> = node.children_by_field_name("init", &mut cursor).collect();
        for part in initial {
            if part.kind() == "local_variable_declaration" {
                init.extend(self.variables(part));
            } else {
                init.push(self.expression(part));
            }
        }
        let updates: Vec<Node> = node.children_by_field_name("update", &mut cursor).collect();
        for part in updates {
            update.push(self.expression(part));
        }
        let condition = node
            .child_by_field_name("condition")
            .map(|condition| self.expression(condition));
        let body = self.required(node, "body");
        self.push(
            node,
            Kind::For {
                init,
                condition,
                update,
                body,
            },
        )
    }

    fn try_statement(&mut self, node: Node<'t>) -> Id {
        let mut resources = Vec::new();
        for resource in node.child_by_field_name("resources").map_or_default(parts) {
            if resource.child_by_field_name("name").is_some() {
                resources.push(self.parameter(resource));
            } else if let Some(only) = parts(resource).first() {
                resources.push(self.expression(*only));
            }
        }
        let block = self.required(node, "body");
        let (mut catches, mut finally) = (Vec::new(), None);
        for part in parts(node) {
            match part.kind() {
                "catch_clause" => catches.push(self.catch(part)),
                "finally_clause" => finally = parts(part).first().map(|block| self.block(*block)),
                _ => {}
            }
        }
        self.push(
            node,
            Kind::Try {
                resources,
                block,
                catches,
                finally,
            },
        )
    }

    fn catch(&mut self, node: Node<'t>) -> Id {
        let parameter = parts(node)
            .into_iter()
            .find(|part| part.kind() == "catch_formal_parameter");
        let parameter = parameter.unwrap_or(node);
        let mods = self.mods(parameter);
        let types = parts(parameter).into_iter().find(|part| part.kind() == "catch_type");
        let types: Vec<Id> = types
            .map_or_default(parts)
            .into_iter()
            .map(|one| self.ty(one))
            .collect();
        let ty = match types[..] {
            [one] => one,
            _ => self.push(parameter, Kind::Other(types)),
        };
        let name = self.field(parameter, "name");
        let variable = Variable {
            name,
            mods,
            ty: Some(ty),
            init: None,
            varargs: false,
        };
        let variable = self.push(parameter, Kind::Variable(Box::new(variable)));
        let block = self.required(node, "body");
        self.push(node, Kind::Catch(variable, block))
    }

    /// A switch statement or expression, each colon label but the last being a case without statements.
    pub(super) fn switch(&mut self, node: Node<'t>) -> Id {
        let selector = self.required(node, "condition");
        let mut cases = Vec::new();
        for group in node.child_by_field_name("body").map_or_default(parts) {
            let labels: Vec<Node> = parts(group)
                .into_iter()
                .filter(|part| part.kind() == "switch_label")
                .collect();
            let rule = group.kind() == "switch_rule";
            let Some((last, before)) = labels.split_last() else {
                continue;
            };
            for label in before {
                cases.push(self.case(*label, *label, false, Vec::new()));
            }
            let body = if rule {
                let body = parts(group).into_iter().filter(|part| part.kind() != "switch_label");
                body.map(|part| self.statement(part)).collect()
            } else {
                self.statements(children(group))
            };
            cases.push(self.case(*last, group, rule, body));
        }
        self.push(node, Kind::Switch(selector, cases))
    }

    fn case(&mut self, label: Node<'t>, whole: Node<'t>, rule: bool, body: Vec<Id>) -> Id {
        let (mut labels, mut guard) = (Vec::new(), None);
        if children(label).iter().any(|part| part.kind() == "default") {
            labels.push(self.push(label, Kind::DefaultLabel));
        }
        for part in parts(label) {
            match part.kind() {
                "guard" => guard = parts(part).first().map(|condition| self.expression(*condition)),
                "pattern" | "type_pattern" | "record_pattern" => {
                    let pattern = self.pattern(part);
                    labels.push(self.push(part, Kind::PatternLabel(pattern)));
                }
                "annotation" | "marker_annotation" | "default" => {}
                _ => {
                    let constant = self.expression(part);
                    labels.push(self.push(part, Kind::ConstantLabel(constant)));
                }
            }
        }
        self.push(
            whole,
            Kind::Case {
                rule,
                labels,
                guard,
                body,
            },
        )
    }
}
