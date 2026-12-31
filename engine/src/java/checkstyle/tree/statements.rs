mod switch;

use super::build::{Builder, Draft, group, kids, leaf, token};
use tree_sitter::Node;

impl Builder<'_> {
    /// `{ ... }` as an SLIST that ends with its RCURLY.
    pub fn block(&self, node: Node) -> Draft {
        let children = kids(node);
        let mut parts = Vec::new();
        for child in &children[1..] {
            if child.kind() == "}" {
                parts.push(leaf("RCURLY", *child));
            } else {
                parts.extend(self.statement(*child));
            }
        }
        token("SLIST", children[0], parts)
    }

    pub fn statement(&self, node: Node) -> Vec<Draft> {
        let one = match node.kind() {
            ";" => leaf("EMPTY_STAT", node),
            "block" => self.block(node),
            "expression_statement" => return self.expression_statement(node),
            "local_variable_declaration" => return self.variables(node, false),
            "if_statement" => return self.branch(node),
            "while_statement"
            | "do_statement"
            | "synchronized_statement"
            | "return_statement"
            | "throw_statement"
            | "break_statement"
            | "continue_statement"
            | "assert_statement"
            | "yield_statement" => self.worded(node),
            "for_statement" => self.counted_loop(node),
            "enhanced_for_statement" => self.each_loop(node),
            "labeled_statement" => return self.labeled(node),
            "try_statement" | "try_with_resources_statement" => self.attempt(node),
            "switch_expression" => self.switch(node),
            "explicit_constructor_invocation" => self.constructor_call(node),
            _ => return self.declaration(node),
        };
        vec![one]
    }

    fn expression_statement(&self, node: Node) -> Vec<Draft> {
        match kids(node).as_slice() {
            [switch, semicolon] if switch.kind() == "switch_expression" => {
                vec![self.switch(*switch), leaf("EMPTY_STAT", *semicolon)]
            }
            [switch] if switch.kind() == "switch_expression" => vec![self.switch(*switch)],
            [expression, semicolon] => vec![self.wrapped(*expression), leaf("SEMI", *semicolon)],
            _ => self.unknown(),
        }
    }

    /// A statement whose first word holds the rest of it.
    fn worded(&self, node: Node) -> Draft {
        let children = kids(node);
        let first = children[0];
        let kind = match first.kind() {
            "while" => "LITERAL_WHILE",
            "do" => "LITERAL_DO",
            "synchronized" => "LITERAL_SYNCHRONIZED",
            "return" => "LITERAL_RETURN",
            "throw" => "LITERAL_THROW",
            "break" => "LITERAL_BREAK",
            "continue" => "LITERAL_CONTINUE",
            "assert" => "LITERAL_ASSERT",
            _ => "LITERAL_YIELD",
        };
        let is_label = matches!(first.kind(), "break" | "continue");
        let holds_statement = matches!(first.kind(), "while" | "do" | "synchronized");
        let mut parts = Vec::new();
        for child in &children[1..] {
            match child.kind() {
                ";" if first.kind() == "do" && parts.is_empty() => parts.push(leaf("EMPTY_STAT", *child)),
                ";" if first.kind() != "while" => parts.push(leaf("SEMI", *child)),
                ":" => parts.push(leaf("COLON", *child)),
                "while" => parts.push(leaf("DO_WHILE", *child)),
                "identifier" if is_label => parts.push(leaf("IDENT", *child)),
                "parenthesized_expression" if holds_statement => parts.extend(self.parenthesized(*child, true)),
                _ if holds_statement => parts.extend(self.statement(*child)),
                _ => parts.push(self.wrapped(*child)),
            }
        }
        token(kind, first, parts)
    }

    /// An `if`, with each `else if` after it: a long chain nests deeper than a call for each could go.
    fn branch(&self, node: Node) -> Vec<Draft> {
        let mut heads: Vec<(Node, Vec<Draft>, Option<Node>)> = Vec::new();
        let mut rest = Some(node);
        let mut last = Vec::new();
        while let Some(node) = rest.take() {
            if node.kind() != "if_statement" {
                last = self.statement(node);
                break;
            }
            let children = kids(node);
            let (Some(condition), Some(body)) = (children.get(1), children.get(2)) else {
                return self.unknown();
            };
            let mut parts = self.parenthesized(*condition, true);
            parts.extend(self.statement(*body));
            heads.push((children[0], parts, children.get(3).copied()));
            rest = children.get(4).copied();
        }
        for (word, mut parts, otherwise) in heads.into_iter().rev() {
            if let Some(otherwise) = otherwise {
                parts.push(token("LITERAL_ELSE", otherwise, std::mem::take(&mut last)));
            }
            last = vec![token("LITERAL_IF", word, parts)];
        }
        last
    }

    fn counted_loop(&self, node: Node) -> Draft {
        let mut parts = Vec::new();
        let mut section = 0;
        let mut inside: Vec<Node> = Vec::new();
        let children = kids(node);
        for child in &children[1..] {
            match child.kind() {
                "(" if section == 0 => parts.push(leaf("LPAREN", *child)),
                "local_variable_declaration" if section == 0 => {
                    let mut declared = self.variables(*child, false);
                    let semicolon = declared.pop();
                    parts.push(group("FOR_INIT", declared));
                    parts.extend(semicolon);
                    section = 1;
                }
                ";" if section == 0 => {
                    let list = self.listed(&std::mem::take(&mut inside));
                    parts.push(group("FOR_INIT", list));
                    parts.push(leaf("SEMI", *child));
                    section = 1;
                }
                ";" if section == 1 => {
                    let list = inside.drain(..).map(|child| self.wrapped(child)).collect();
                    parts.push(group("FOR_CONDITION", list));
                    parts.push(leaf("SEMI", *child));
                    section = 2;
                }
                ")" if section == 2 => {
                    let list = self.listed(&std::mem::take(&mut inside));
                    parts.push(group("FOR_ITERATOR", list));
                    parts.push(leaf("RPAREN", *child));
                    section = 3;
                }
                _ if section == 3 => parts.extend(self.statement(*child)),
                _ => inside.push(*child),
            }
        }
        token("LITERAL_FOR", children[0], parts)
    }

    fn listed(&self, nodes: &[Node]) -> Vec<Draft> {
        if nodes.is_empty() {
            Vec::new()
        } else {
            vec![group("ELIST", self.separated(nodes))]
        }
    }

    fn each_loop(&self, node: Node) -> Draft {
        let children = kids(node);
        let mut parts = Vec::new();
        let Some(colon) = children.iter().position(|child| child.kind() == ":") else {
            self.unknown();
            return leaf("LITERAL_FOR", node);
        };
        parts.push(leaf("LPAREN", children[1]));
        let clause = vec![
            group("VARIABLE_DEF", self.declared(&children[2..colon])),
            leaf("COLON", children[colon]),
            self.wrapped(children[colon + 1]),
        ];
        parts.push(group("FOR_EACH_CLAUSE", clause));
        parts.push(leaf("RPAREN", children[colon + 2]));
        parts.extend(children[colon + 3..].iter().flat_map(|child| self.statement(*child)));
        token("LITERAL_FOR", children[0], parts)
    }

    fn labeled(&self, node: Node) -> Vec<Draft> {
        match kids(node).as_slice() {
            [label, colon, statement] => {
                let mut parts = vec![leaf("IDENT", *label)];
                parts.extend(self.statement(*statement));
                vec![token("LABELED_STAT", *colon, parts)]
            }
            _ => self.unknown(),
        }
    }

    fn attempt(&self, node: Node) -> Draft {
        let children = kids(node);
        let parts = children[1..].iter().map(|child| match child.kind() {
            "block" => self.block(*child),
            "resource_specification" => self.resources(*child),
            _ => self.handler(*child),
        });
        token("LITERAL_TRY", children[0], parts.collect())
    }

    fn handler(&self, node: Node) -> Draft {
        let children = kids(node);
        let is_finally = node.kind() == "finally_clause";
        let parts = children[1..].iter().map(|child| match child.kind() {
            "(" => leaf("LPAREN", *child),
            ")" => leaf("RPAREN", *child),
            "block" => self.block(*child),
            _ => group("PARAMETER_DEF", self.declared(&kids(*child))),
        });
        token(
            if is_finally { "LITERAL_FINALLY" } else { "LITERAL_CATCH" },
            children[0],
            parts.collect(),
        )
    }

    fn resources(&self, node: Node) -> Draft {
        let children = kids(node);
        let (open, close) = (children[0], children[children.len() - 1]);
        let mut list = &children[1..children.len() - 1];
        let mut trailing = None;
        if let Some((last, rest)) = list.split_last()
            && last.kind() == ";"
        {
            trailing = Some(leaf("SEMI", *last));
            list = rest;
        }
        let resources = list.iter().map(|child| match child.kind() {
            ";" => leaf("SEMI", *child),
            _ => group("RESOURCE", self.resource(*child)),
        });
        let mut parts = vec![leaf("LPAREN", open), group("RESOURCES", resources.collect())];
        parts.extend(trailing);
        parts.push(leaf("RPAREN", close));
        group("RESOURCE_SPECIFICATION", parts)
    }

    fn resource(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        match (children.as_slice(), node.child_by_field_name("value")) {
            ([variable], None) => self.expression(*variable),
            (_, Some(value)) => {
                let equals = children.len() - 2;
                let mut parts = self.declared(&children[..equals]);
                parts.push(token("ASSIGN", children[equals], vec![self.wrapped(value)]));
                parts
            }
            _ => self.unknown(),
        }
    }
}
