use super::sites::Site;
use super::values;
use crate::context::calls::Use;
use crate::engine::source::{named_children, parent, walk};
use tree_sitter::Node;

const DEEPEST_ALIAS: usize = 16;

struct Walk {
    uses: Vec<Use>,
    followed: Vec<usize>,
    awaited: bool,
}

pub fn of(site: &Site, call: Node) -> (Vec<Use>, bool) {
    let mut walk = Walk { uses: Vec::new(), followed: Vec::new(), awaited: false };
    walk.value(site, call);
    (walk.uses, walk.awaited)
}

fn is(node: Node, field: &str, child: Node) -> bool {
    node.child_by_field_name(field).is_some_and(|found| found.id() == child.id())
}

fn text<'a>(site: &'a Site, node: Node) -> &'a str {
    site.file.text_of(node)
}

fn passed(site: &Site, list: Node, child: Node) -> Use {
    let all = values::listed(list);
    let position = all.iter().position(|argument| argument.id() == child.id()).unwrap_or(0);
    let function = parent(list).and_then(|call| call.child_by_field_name("function"));
    let into = function.map(|it| match it.kind() {
        "field_expression" => it.child_by_field_name("field").unwrap_or(it),
        _ => it,
    });
    let file = function.and_then(|function| {
        let resolved = site.model.resolve(function)?;
        let at = site.table.at(&resolved).first()?;
        Some(site.table.list[*at].function.file.clone())
    });
    let others = all.iter().enumerate().filter(|(at, _)| *at != position).map(|(_, it)| values::constant(site, *it));
    Use::Passed {
        into: into.map_or_else(String::new, |it| text(site, it).to_string()),
        file,
        position,
        others: others.collect(),
    }
}

impl Walk {
    fn check(&mut self, against: Option<String>) {
        self.uses.push(Use::Check { against });
    }

    fn block(&mut self, site: &Site, block: Node) {
        let Some(above) = parent(block) else { return };
        match above.kind() {
            "function_item" => {
                if above.child_by_field_name("return_type").is_some() {
                    self.uses.push(Use::Returned);
                }
            }
            _ => self.value(site, block),
        }
    }

    fn value(&mut self, site: &Site, child: Node) {
        let Some(above) = parent(child) else { return };
        match above.kind() {
            "await_expression" => {
                self.awaited = true;
                self.value(site, above);
            }
            "parenthesized_expression"
            | "reference_expression"
            | "type_cast_expression"
            | "else_clause"
            | "unsafe_block"
            | "async_block" => self.value(site, above),
            "try_expression" => {
                self.uses.push(Use::Method { name: "?".to_string(), constants: Vec::new() });
                self.value(site, above);
            }
            "expression_statement" => {
                let last = named_children(above).last().is_some_and(|it| it.kind() == "if_expression");
                let tail = !text(site, above).ends_with(';') && !last;
                if tail {
                    self.value(site, above)
                }
            }
            "block" => {
                let tail = named_children(above).last().is_some_and(|it| it.id() == child.id());
                if tail {
                    self.block(site, above)
                }
            }
            "match_arm" if is(above, "value", child) => match parent(above).and_then(parent) {
                Some(matched) => self.value(site, matched),
                None => self.uses.push(Use::Opaque),
            },
            "if_expression" if is(above, "condition", child) => self.check(None),
            "if_expression" => self.value(site, above),
            "while_expression" if is(above, "condition", child) => self.check(None),
            "match_expression" if is(above, "value", child) => self.check(None),
            "let_condition" => self.check(None),
            "unary_expression" if text(site, above).starts_with('!') => self.check(None),
            "binary_expression" => self.binary(site, above, child),
            "return_expression" | "closure_expression" => self.uses.push(Use::Returned),
            "field_expression" if is(above, "value", child) => self.member(site, above),
            "arguments" => self.uses.push(passed(site, above, child)),
            "let_declaration" if is(above, "value", child) => self.binding(site, above),
            _ => self.uses.push(Use::Opaque),
        }
    }

    fn member(&mut self, site: &Site, access: Node) {
        let name = access.child_by_field_name("field").map_or_else(String::new, |it| text(site, it).to_string());
        let call = super::sites::callee(access);
        match call {
            Some(call) => {
                let arguments = call.child_by_field_name("arguments").map(values::listed).unwrap_or_default();
                let constants = arguments.into_iter().map(|it| values::constant(site, it)).collect();
                self.uses.push(Use::Method { name, constants });
            }
            None => self.uses.push(Use::Field { name }),
        }
    }

    fn binary(&mut self, site: &Site, above: Node, child: Node) {
        let operator = above.child_by_field_name("operator").map_or("", |it| text(site, it));
        let other = above.child_by_field_name(if is(above, "left", child) { "right" } else { "left" });
        match operator {
            "&&" | "||" => self.check(None),
            "==" | "!=" => match other.and_then(|it| values::constant(site, it)) {
                Some(value) => self.check(Some(value)),
                None => self.uses.push(Use::Opaque),
            },
            _ => self.uses.push(Use::Opaque),
        }
    }

    fn binding(&mut self, site: &Site, declaration: Node) {
        let Some(pattern) = declaration.child_by_field_name("pattern") else { return };
        if text(site, pattern) == "_" {
            return;
        }
        let scope = parent(declaration).filter(|it| it.kind() == "block");
        let (Some(scope), "identifier") = (scope, pattern.kind()) else {
            self.uses.push(Use::Opaque);
            return;
        };
        if self.followed.len() >= DEEPEST_ALIAS {
            self.uses.push(Use::Opaque);
            return;
        }
        self.followed.push(declaration.id());
        let name = text(site, pattern);
        let (mut references, mut hidden) = (Vec::new(), false);
        walk(scope, |node| {
            if node.start_byte() < declaration.end_byte() {
                return;
            }
            if node.kind() == "token_tree" || node.kind() == "string_literal" {
                hidden |= super::words(text(site, node)).any(|word| word == name);
            }
            if node.kind() == "shorthand_field_initializer" {
                hidden |= text(site, node) == name;
            }
            if node.kind() == "identifier" && text(site, node) == name {
                references.push(node);
            }
        });
        if hidden {
            self.uses.push(Use::Opaque);
        }
        for reference in references {
            self.value(site, reference);
        }
    }
}
