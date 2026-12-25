use super::sources::{Function, Index, Kinds};
use crate::engine::source::named_children;
use std::collections::BTreeSet;
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Acts,
    Holds,
}

impl<'s> Index<'s> {
    pub fn constant(&self, name: &str) -> Kinds {
        self.constants.get(name).cloned()
    }

    pub fn acts(&self, name: &str) -> Kinds {
        let checks = self.functions.get(name)?;
        union(
            checks
                .iter()
                .map(|function| self.function(*function, 1, Asked::Acts, 0)),
        )
    }

    fn function(&self, function: Function<'s>, position: usize, asked: Asked, depth: u8) -> Kinds {
        if depth > 6 {
            return None;
        }
        let parameters = function.node.child_by_field_name("parameters")?;
        let parameter = named_children(parameters)
            .into_iter()
            .filter(|part| part.kind() == "parameter")
            .nth(position)?;
        let name = &function.text[parameter.child_by_field_name("pattern")?.byte_range()];
        let reader = Reader {
            index: self,
            text: function.text,
            node: name,
            depth,
        };
        let body = function.node.child_by_field_name("body")?;
        let skipped =
            |part: &Node| part.kind().ends_with("comment") || part.kind() == "attribute_item" || reader.inert(*part);
        let statements: Vec<Node<'s>> = named_children(body).into_iter().filter(|part| !skipped(part)).collect();
        let first = *statements.first()?;
        let first = if first.kind() == "expression_statement" {
            first.named_child(0)?
        } else {
            first
        };
        match asked {
            Asked::Acts => reader.acting(first, statements.len() == 1),
            Asked::Holds => reader.answering(first, statements.len() == 1),
        }
    }
}

fn union(all: impl Iterator<Item = Kinds>) -> Kinds {
    let mut joined = BTreeSet::new();
    let mut empty = true;
    for kinds in all {
        joined.extend(kinds?);
        empty = false;
    }
    (!empty).then_some(joined)
}

struct Reader<'a, 's> {
    index: &'a Index<'s>,
    text: &'s str,
    node: &'s str,
    depth: u8,
}

impl<'s> Reader<'_, 's> {
    fn text_of(&self, node: Node) -> &'s str {
        &self.text[node.byte_range()]
    }

    fn inert(&self, statement: Node) -> bool {
        match statement.kind() {
            "use_declaration" | "const_item" => true,
            "let_declaration" => statement
                .child_by_field_name("value")
                .is_some_and(|value| value.kind().ends_with("_literal")),
            _ => false,
        }
    }

    fn acting(&self, first: Node<'s>, alone: bool) -> Kinds {
        match first.kind() {
            "if_expression" if first.child_by_field_name("alternative").is_none() => {
                let condition = first.child_by_field_name("condition")?;
                let consequence = first.child_by_field_name("consequence")?;
                if self.leaves(consequence) {
                    self.rejected(condition)
                } else {
                    alone.then(|| self.held(condition)).flatten()
                }
            }
            "match_expression" if alone => self.matched(first),
            "call_expression" if alone => self.called(first, Asked::Acts),
            "let_declaration" => {
                let value = first.child_by_field_name("value")?;
                let Some(otherwise) = first.child_by_field_name("alternative") else {
                    return (value.kind() == "match_expression" && self.gives_up(value))
                        .then(|| self.matched(value))
                        .flatten();
                };
                if !self.leaves(otherwise) {
                    return None;
                }
                match value.kind() {
                    "match_expression" => self.matched(value),
                    "call_expression" => self.called(value, Asked::Holds),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn answering(&self, first: Node<'s>, alone: bool) -> Kinds {
        if first.kind() == "if_expression" && first.child_by_field_name("alternative").is_none() {
            let consequence = first.child_by_field_name("consequence")?;
            return self
                .leaves(consequence)
                .then(|| self.rejected(first.child_by_field_name("condition")?))
                .flatten();
        }
        if first.kind() == "let_declaration" {
            let value = first.child_by_field_name("value")?;
            let leaves = first
                .child_by_field_name("alternative")
                .is_some_and(|block| self.leaves(block));
            return leaves
                .then(|| {
                    if value.kind() == "call_expression" {
                        self.called(value, Asked::Holds)
                    } else {
                        None
                    }
                })
                .flatten();
        }
        alone.then(|| self.held(first)).flatten()
    }

    fn leaves(&self, block: Node) -> bool {
        let text: String = self.text_of(block).split_whitespace().collect();
        let text = text.trim_start_matches('{').trim_end_matches('}').trim_end_matches(';');
        matches!(
            text,
            "" | "()" | "return" | "returnfalse" | "returnNone" | "false" | "None"
        )
    }

    fn gives_up(&self, expression: Node) -> bool {
        let arms = expression.child_by_field_name("body").map_or_default(named_children);
        arms.iter().any(|arm| {
            let wildcard = arm
                .child_by_field_name("pattern")
                .is_some_and(|pattern| self.text_of(pattern) == "_");
            let value = arm.child_by_field_name("value").map(|value| self.text_of(value));
            wildcard && value.is_some_and(|value| matches!(value, "return" | "{ return }" | "{ return; }"))
        })
    }

    fn matched(&self, expression: Node<'s>) -> Kinds {
        if !self.is_kind(expression.child_by_field_name("value")?) {
            return None;
        }
        let mut kinds = BTreeSet::new();
        for arm in named_children(expression.child_by_field_name("body")?) {
            if arm.kind() != "match_arm" {
                continue;
            }
            let pattern = arm.child_by_field_name("pattern")?;
            let guard = pattern.child_by_field_name("condition");
            let alternatives = match guard {
                Some(_) => pattern.named_child(0),
                None => Some(pattern),
            };
            let names = alternatives.and_then(|alternatives| self.patterns(alternatives));
            match (names, guard) {
                (Some(names), _) => kinds.extend(names),
                (None, Some(guard)) => kinds.extend(self.held(guard).or_else(|| self.listed(guard))?),
                (None, None) if self.leaves(arm.child_by_field_name("value")?) => {}
                (None, None) => return None,
            }
        }
        Some(kinds)
    }

    fn listed(&self, guard: Node) -> Kinds {
        if guard.kind() != "call_expression" {
            return None;
        }
        let function = guard.child_by_field_name("function")?;
        let list = function.child_by_field_name("value")?;
        (self.text_of(function.child_by_field_name("field")?) == "contains").then_some(())?;
        self.index
            .constants
            .get(self.text_of(list).rsplit("::").next()?)
            .cloned()
    }

    fn patterns(&self, pattern: Node) -> Kinds {
        match pattern.kind() {
            "string_literal" => Some(BTreeSet::from([self.text_of(pattern).trim_matches('"').to_string()])),
            "or_pattern" => union(named_children(pattern).into_iter().map(|part| self.patterns(part))),
            _ => None,
        }
    }

    fn is_kind(&self, expression: Node) -> bool {
        let text: String = self.text_of(expression).split_whitespace().collect();
        text == format!("{}.tag()", self.node) || text == format!("{}.kind()", self.node)
    }

    fn rejected(&self, condition: Node<'s>) -> Kinds {
        match condition.kind() {
            "parenthesized_expression" => self.rejected(condition.named_child(0)?),
            "unary_expression" if self.text_of(condition).starts_with('!') => self.held(condition.named_child(0)?),
            "binary_expression" => {
                let left = condition.child_by_field_name("left")?;
                let right = condition.child_by_field_name("right")?;
                match self.text_of(condition.child_by_field_name("operator")?) {
                    "||" => self.rejected(left),
                    "&&" => union([left, right].into_iter().map(|side| self.rejected(side))),
                    "!=" if self.is_kind(left) => self.patterns(right),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn held(&self, condition: Node<'s>) -> Kinds {
        match condition.kind() {
            "parenthesized_expression" => self.held(condition.named_child(0)?),
            "binary_expression" => {
                let left = condition.child_by_field_name("left")?;
                let right = condition.child_by_field_name("right")?;
                match self.text_of(condition.child_by_field_name("operator")?) {
                    "&&" => self.held(left),
                    "||" => union([left, right].into_iter().map(|side| self.held(side))),
                    "==" if self.is_kind(left) => self.patterns(right),
                    _ => None,
                }
            }
            "let_chain" => self.held(condition.named_child(0)?),
            "macro_invocation" => self.matches(condition),
            "call_expression" => self.called(condition, Asked::Holds),
            _ => None,
        }
    }

    fn matches(&self, invocation: Node) -> Kinds {
        let text = self.text_of(invocation).strip_prefix("matches!(")?.strip_suffix(')')?;
        let (value, patterns) = text.split_once(',')?;
        let value: String = value.split_whitespace().collect();
        (value == format!("{}.tag()", self.node) || value == format!("{}.kind()", self.node)).then_some(())?;
        let patterns = patterns.trim().trim_end_matches(',').split('|').map(str::trim);
        patterns
            .map(|one| Some(one.strip_prefix('"')?.strip_suffix('"')?.to_string()))
            .collect()
    }

    fn called(&self, call: Node<'s>, asked: Asked) -> Kinds {
        let function = call.child_by_field_name("function")?;
        let arguments = named_children(call.child_by_field_name("arguments")?);
        if function.kind() == "field_expression" {
            let list = function.child_by_field_name("value")?;
            let contains = self.text_of(function.child_by_field_name("field")?) == "contains";
            let ours = arguments
                .first()
                .is_some_and(|argument| self.is_kind_reference(*argument));
            return (contains && ours)
                .then(|| {
                    self.index
                        .constants
                        .get(self.text_of(list).rsplit("::").next()?)
                        .cloned()
                })
                .flatten();
        }
        let position = arguments
            .iter()
            .position(|argument| self.text_of(*argument) == self.node)?;
        let name = self.text_of(function).rsplit("::").next()?;
        let callees = self.index.functions.get(name)?;
        union(
            callees
                .iter()
                .map(|callee| self.index.function(*callee, position, asked, self.depth + 1)),
        )
    }

    fn is_kind_reference(&self, argument: Node) -> bool {
        argument.kind() == "reference_expression"
            && argument
                .child_by_field_name("value")
                .is_some_and(|value| self.is_kind(value))
    }
}
