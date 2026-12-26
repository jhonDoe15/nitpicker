use super::sites::{Site, binds};
use super::values;
use crate::context::calls::{Constant, Use};
use crate::engine::source::{named_children, parent};
use tree_sitter::Node;

const DEEPEST_ALIAS: usize = 16;

struct Walk {
    uses: Vec<Use>,
    followed: Vec<usize>,
    awaited: bool,
}

pub fn of(site: &Site, call: Node) -> (Vec<Use>, bool) {
    let mut walk = Walk {
        uses: Vec::new(),
        followed: Vec::new(),
        awaited: false,
    };
    walk.value(site, call);
    (walk.uses, walk.awaited)
}

fn is(node: Node, field: &str, child: Node) -> bool {
    node.child_by_field_name(field)
        .is_some_and(|found| found.id() == child.id())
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
        let at = *site.table.at(&resolved, site.unit.root.as_deref()).first()?;
        Some(site.table.list[at].function.file.clone())
    });
    let others = all
        .iter()
        .enumerate()
        .filter(|(at, _)| *at != position)
        .map(|(_, it)| values::constant(site, *it));
    Use::Passed {
        into: into.map_or_else(String::new, |it| text(site, it).to_string()),
        file,
        position,
        others: others.collect(),
    }
}

impl Walk {
    fn check(&mut self, against: Option<Constant>) {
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

    fn matched(&mut self, binding: bool) {
        if binding {
            self.uses.push(Use::Opaque);
        } else {
            self.check(None);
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
                self.uses.push(Use::Method {
                    name: "?".to_string(),
                    constants: Vec::new(),
                });
                self.value(site, above);
            }
            "expression_statement" => {
                if !text(site, above).ends_with(';') && is_last(above) {
                    self.value(site, above);
                }
            }
            "block" => {
                if is_last(child) {
                    self.block(site, above);
                }
            }
            "match_arm" if is(above, "value", child) => match parent(above).and_then(parent) {
                Some(matched) => self.value(site, matched),
                None => self.uses.push(Use::Opaque),
            },
            "if_expression" if !is(above, "condition", child) => self.value(site, above),
            _ => self.used(site, above, child),
        }
    }

    /// The use a node makes of the value of one of its parts.
    fn used(&mut self, site: &Site, above: Node, child: Node) {
        match above.kind() {
            "if_expression" => self.check(None),
            "while_expression" if is(above, "condition", child) => self.check(None),
            "match_expression" if is(above, "value", child) => {
                let mut patterns = arm_patterns(above).into_iter();
                self.matched(patterns.any(|it| values::binds_any(site.file, it)));
            }
            "let_condition" => {
                let pattern = above.child_by_field_name("pattern");
                self.matched(pattern.is_some_and(|it| values::binds_any(site.file, it)));
            }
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
        let name = access
            .child_by_field_name("field")
            .map_or_else(String::new, |it| text(site, it).to_string());
        let call = super::sites::callee(access);
        match call {
            Some(call) => {
                let arguments = call.child_by_field_name("arguments").map_or_default(values::listed);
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
        let Some(pattern) = declaration.child_by_field_name("pattern") else {
            return;
        };
        if text(site, pattern) == "_" {
            return;
        }
        if declaration.child_by_field_name("alternative").is_some() {
            self.matched(values::binds_any(site.file, pattern));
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
        let (references, hidden) = mentions(site, scope, declaration, name);
        if hidden {
            self.uses.push(Use::Opaque);
        }
        for reference in references {
            self.value(site, reference);
        }
    }
}

fn is_last(node: Node) -> bool {
    let after = std::iter::successors(node.next_named_sibling(), Node::next_named_sibling);
    after.into_iter().all(|it| it.kind().ends_with("comment"))
}

fn arm_patterns(matched: Node) -> Vec<Node> {
    let arms = matched.child_by_field_name("body").map_or_default(named_children);
    arms.into_iter()
        .filter_map(|arm| arm.child_by_field_name("pattern"))
        .collect()
}

fn word(letter: Option<char>) -> bool {
    letter.is_some_and(|it| it.is_alphanumeric() || it == '_')
}

fn mentions<'t>(site: &Site, scope: Node<'t>, declaration: Node, name: &str) -> (Vec<Node<'t>>, bool) {
    let (mut references, mut hidden) = (Vec::new(), false);
    let from = declaration.end_byte();
    let mut cursor = scope.walk();
    let rebound = scope.named_children(&mut cursor).find(|it| {
        let pattern = it
            .child_by_field_name("pattern")
            .filter(|_| it.kind() == "let_declaration");
        it.start_byte() >= from && pattern.is_some_and(|it| it.kind() == "identifier" && text(site, it) == name)
    });
    let rest = &site.file.text[from..rebound.unwrap_or(scope).end_byte()];
    for (offset, _) in rest.match_indices(name) {
        if word(rest[..offset].chars().next_back()) || word(rest[offset + name.len()..].chars().next()) {
            continue;
        }
        let start = from + offset;
        let Some(node) = scope.descendant_for_byte_range(start, start + name.len()) else {
            continue;
        };
        let inside = std::iter::successors(Some(node), |at| parent(*at).filter(|it| it.id() != scope.id()));
        let mut kinds = inside.map(|it| it.kind());
        hidden |= kinds.any(|kind| matches!(kind, "token_tree" | "string_literal" | "shorthand_field_initializer"));
        let exact = node.kind() == "identifier" && text(site, node) == name;
        if exact && !binds(node) && !values::shadowed(site.file, node, name, declaration) {
            references.push(node);
        }
    }
    (references, hidden)
}
