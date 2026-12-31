use super::super::build::{Builder, Draft, group, is_annotation, kids, leaf, named, token};
use tree_sitter::Node;

impl Builder<'_> {
    pub fn switch(&self, node: Node) -> Draft {
        let children = kids(node);
        let mut parts = Vec::new();
        for child in &children[1..] {
            if child.kind() == "parenthesized_expression" {
                parts.extend(self.parenthesized(*child, true));
                continue;
            }
            let mut labels = Vec::new();
            for child in kids(*child) {
                let part = match child.kind() {
                    "{" => leaf("LCURLY", child),
                    "}" => leaf("RCURLY", child),
                    "switch_rule" => group("SWITCH_RULE", self.rule(child)),
                    _ => {
                        labels.extend(self.cases(child));
                        if labels.last().is_none_or(|last| last.kind != "SLIST") {
                            continue;
                        }
                        group("CASE_GROUP", std::mem::take(&mut labels))
                    }
                };
                if !labels.is_empty() {
                    parts.push(group("CASE_GROUP", std::mem::take(&mut labels)));
                }
                parts.push(part);
            }
        }
        token("LITERAL_SWITCH", children[0], parts)
    }

    fn rule(&self, node: Node) -> Vec<Draft> {
        match kids(node).as_slice() {
            [label, arrow, body] => {
                let mut parts = vec![self.label(*label, None), leaf("LAMBDA", *arrow)];
                match kids(*body).as_slice() {
                    [expression, semicolon] if body.kind() == "expression_statement" => {
                        parts.push(self.wrapped(*expression));
                        parts.push(leaf("SEMI", *semicolon));
                    }
                    _ => parts.extend(self.statement(*body)),
                }
                parts
            }
            _ => self.unknown(),
        }
    }

    fn cases(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let mut parts = Vec::new();
        let mut statements = Vec::new();
        for (at, child) in children.iter().enumerate() {
            match child.kind() {
                "switch_label" => parts.push(self.label(*child, children.get(at + 1).copied())),
                ":" => {}
                _ => statements.extend(self.statement(*child)),
            }
        }
        if !statements.is_empty() {
            parts.push(group("SLIST", statements));
        }
        parts
    }

    fn label(&self, node: Node, colon: Option<Node>) -> Draft {
        let children = kids(node);
        let first = children[0];
        let mut parts: Vec<Draft> = Vec::new();
        for child in &children[1..] {
            match child.kind() {
                "," => parts.push(leaf("COMMA", *child)),
                // The grammar reads the word of `case null, default` as a name.
                "identifier" if self.text(*child) == "default" => parts.push(leaf("LITERAL_DEFAULT", *child)),
                "pattern" => parts.extend(kids(*child).into_iter().map(|child| self.pattern(child))),
                "guard" => {
                    let guarded = parts.pop().into_iter().chain(self.guard(*child).into_iter());
                    let word = kids(*child)[0];
                    parts.push(group(
                        "PATTERN_DEF",
                        vec![token("LITERAL_WHEN", word, guarded.collect())],
                    ));
                }
                _ => parts.push(self.wrapped(*child)),
            }
        }
        parts.extend(colon.map(|colon| leaf("COLON", colon)));
        token(
            if first.kind() == "default" {
                "LITERAL_DEFAULT"
            } else {
                "LITERAL_CASE"
            },
            first,
            parts,
        )
    }

    fn guard(&self, node: Node) -> Option<Draft> {
        kids(node).get(1).map(|condition| self.wrapped(*condition))
    }

    pub fn pattern(&self, node: Node) -> Draft {
        let children = kids(node);
        if node.kind() != "record_pattern" {
            return match children.as_slice() {
                [only] if self.text(*only) == "_" => leaf("UNNAMED_PATTERN_DEF", *only),
                _ => group("PATTERN_VARIABLE_DEF", self.declared(&children)),
            };
        }
        let mut parts = vec![group("MODIFIERS", Vec::new()), self.type_token(children[0])];
        let body = named(node, "record_pattern_body").map(kids).unwrap_or_default();
        let [open, list @ .., close] = body.as_slice() else {
            self.unknown();
            return leaf("RECORD_PATTERN_DEF", node);
        };
        parts.push(leaf("LPAREN", *open));
        let components = list.iter().map(|child| match child.kind() {
            "," => leaf("COMMA", *child),
            _ => self.pattern(*child),
        });
        parts.push(group("RECORD_PATTERN_COMPONENTS", components.collect()));
        parts.push(leaf("RPAREN", *close));
        group("RECORD_PATTERN_DEF", parts)
    }

    pub fn instance_of(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let [left, word, right @ ..] = children.as_slice() else {
            return self.unknown();
        };
        let mut parts = self.expression(*left);
        parts.push(match right {
            [pattern] if pattern.kind() == "record_pattern" => self.pattern(*pattern),
            [only] => self.type_token(*only),
            _ => group("PATTERN_VARIABLE_DEF", self.pattern_variable(right)),
        });
        vec![token("LITERAL_INSTANCEOF", *word, parts)]
    }

    /// `final Type name`, where the annotations of the type count as modifiers.
    fn pattern_variable(&self, nodes: &[Node]) -> Vec<Draft> {
        let mut modifiers = Vec::new();
        let mut parts = Vec::new();
        for node in nodes {
            match node.kind() {
                "final" => modifiers.push(leaf("FINAL", *node)),
                "annotated_type" => {
                    let (annotations, types): (Vec<_>, Vec<_>) = kids(*node).into_iter().partition(is_annotation);
                    modifiers.extend(annotations.into_iter().map(|child| self.annotation(child)));
                    let types = types.into_iter().flat_map(|child| self.type_parts(child)).collect();
                    parts.push(group("TYPE", types));
                }
                "identifier" => parts.push(leaf("IDENT", *node)),
                _ => parts.push(self.type_token(*node)),
            }
        }
        parts.insert(0, group("MODIFIERS", modifiers));
        parts
    }
}
