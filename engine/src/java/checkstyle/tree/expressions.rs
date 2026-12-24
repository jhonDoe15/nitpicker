use super::build::{Builder, Draft, group, is_annotation, kids, leaf, named, spanning, token};
use tree_sitter::Node;

fn binary(operator: &str) -> Option<&'static str> {
    Some(match operator {
        "+" => "PLUS",
        "-" => "MINUS",
        "*" => "STAR",
        "/" => "DIV",
        "%" => "MOD",
        "<<" => "SL",
        ">>" => "SR",
        ">>>" => "BSR",
        "<" => "LT",
        ">" => "GT",
        "<=" => "LE",
        ">=" => "GE",
        "==" => "EQUAL",
        "!=" => "NOT_EQUAL",
        "&" => "BAND",
        "|" => "BOR",
        "^" => "BXOR",
        "&&" => "LAND",
        "||" => "LOR",
        "=" => "ASSIGN",
        "+=" => "PLUS_ASSIGN",
        "-=" => "MINUS_ASSIGN",
        "*=" => "STAR_ASSIGN",
        "/=" => "DIV_ASSIGN",
        "%=" => "MOD_ASSIGN",
        "<<=" => "SL_ASSIGN",
        ">>=" => "SR_ASSIGN",
        ">>>=" => "BSR_ASSIGN",
        "&=" => "BAND_ASSIGN",
        "|=" => "BOR_ASSIGN",
        "^=" => "BXOR_ASSIGN",
        _ => return None,
    })
}

fn unary(operator: &str) -> Option<&'static str> {
    Some(match operator {
        "+" => "UNARY_PLUS",
        "-" => "UNARY_MINUS",
        "!" => "LNOT",
        "~" => "BNOT",
        _ => return None,
    })
}

fn word(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "identifier" | "underscore_pattern" => "IDENT",
        "this" => "LITERAL_THIS",
        "super" => "LITERAL_SUPER",
        "true" => "LITERAL_TRUE",
        "false" => "LITERAL_FALSE",
        "null_literal" => "LITERAL_NULL",
        "character_literal" => "CHAR_LITERAL",
        _ => return None,
    })
}

fn number(text: &str, is_hexadecimal: bool) -> &'static str {
    match text.as_bytes().last() {
        Some(b'l' | b'L') => "NUM_LONG",
        Some(b'd' | b'D') if !is_hexadecimal => "NUM_DOUBLE",
        _ => "NUM_INT",
    }
}

fn floating(text: &str) -> &'static str {
    if text.ends_with(['d', 'D']) { "NUM_DOUBLE" } else { "NUM_FLOAT" }
}

impl Builder<'_> {
    /// An expression in the EXPR token its place gives it; a lambda goes without.
    pub fn wrapped(&self, node: Node) -> Draft {
        match node.kind() {
            "lambda_expression" => self.lambda(node),
            "array_initializer" => self.array_initializer(node),
            _ => group("EXPR", self.expression(node)),
        }
    }

    pub fn array_initializer(&self, node: Node) -> Draft {
        self.braced("ARRAY_INIT", node, |child| self.wrapped(child))
    }

    /// The tokens of an expression without its EXPR. Parentheses are tokens beside what they hold.
    pub fn expression(&self, node: Node) -> Vec<Draft> {
        let single = match node.kind() {
            "decimal_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => {
                leaf(number(self.text(node), false), node)
            }
            "hex_integer_literal" => leaf(number(self.text(node), true), node),
            "decimal_floating_point_literal" | "hex_floating_point_literal" => leaf(floating(self.text(node)), node),
            "string_literal" => self.string(node),
            "lambda_expression" => self.lambda(node),
            "parenthesized_expression" => return self.parenthesized(node, false),
            "binary_expression" | "assignment_expression" => return self.operation(node),
            "unary_expression" | "update_expression" => return self.prefixed(node),
            "ternary_expression" => return self.ternary(node),
            "instanceof_expression" => return self.instance_of(node),
            "cast_expression" => return self.cast(node),
            "field_access" => return self.access(node),
            "class_literal" => return self.class_literal(node),
            "array_access" => return self.element(node),
            "method_invocation" => return self.call(node),
            "method_reference" => return self.reference(node),
            "object_creation_expression" => return self.creation(node),
            "array_creation_expression" => self.array_creation(node),
            "switch_expression" => self.switch(node),
            kind => match word(kind) {
                Some(kind) => leaf(kind, node),
                None => return self.unknown(),
            },
        };
        vec![single]
    }

    fn string(&self, node: Node) -> Draft {
        let text = self.text(node);
        if named(node, "string_interpolation").is_some() {
            self.unknown();
        }
        if !text.starts_with("\"\"\"") {
            return leaf("STRING_LITERAL", node);
        }
        let (start, end) = (node.start_byte(), node.end_byte());
        let kids = vec![
            spanning("TEXT_BLOCK_CONTENT", (start + 3, end - 3), Vec::new()),
            spanning("TEXT_BLOCK_LITERAL_END", (end - 3, end), Vec::new()),
        ];
        spanning("TEXT_BLOCK_LITERAL_BEGIN", (start, start + 3), kids)
    }

    /// `( expression )`; the parentheses of a statement hold an EXPR, those inside an expression do not.
    pub fn parenthesized(&self, node: Node, is_statement: bool) -> Vec<Draft> {
        match kids(node).as_slice() {
            [open, inner, close] => {
                let mut parts = vec![leaf("LPAREN", *open)];
                if is_statement {
                    parts.push(self.wrapped(*inner));
                } else {
                    parts.extend(self.expression(*inner));
                }
                parts.push(leaf("RPAREN", *close));
                parts
            }
            _ => self.unknown(),
        }
    }

    fn operation(&self, node: Node) -> Vec<Draft> {
        // A long chain of `+` nests to the left, deeper than a call for each operand could go.
        let mut operations = Vec::new();
        let mut left = node;
        while matches!(left.kind(), "binary_expression" | "assignment_expression") {
            let children = kids(left);
            let [first, operator, right] = children.as_slice() else { return self.unknown() };
            operations.push((*operator, *right));
            left = *first;
        }
        let mut parts = self.expression(left);
        for (operator, right) in operations.into_iter().rev() {
            let Some(kind) = binary(operator.kind()) else { return self.unknown() };
            parts.extend(self.expression(right));
            parts = vec![token(kind, operator, parts)];
        }
        parts
    }

    fn prefixed(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let [first, second] = children.as_slice() else { return self.unknown() };
        let (kind, operator, operand) = match (first.kind(), second.kind()) {
            ("++", _) => ("INC", first, second),
            ("--", _) => ("DEC", first, second),
            (_, "++") => ("POST_INC", second, first),
            (_, "--") => ("POST_DEC", second, first),
            (operator, _) => match unary(operator) {
                Some(kind) => (kind, first, second),
                None => return self.unknown(),
            },
        };
        vec![token(kind, *operator, self.expression(*operand))]
    }

    fn ternary(&self, node: Node) -> Vec<Draft> {
        match kids(node).as_slice() {
            [condition, question, yes, colon, no] => {
                let mut parts = self.expression(*condition);
                parts.extend(self.expression(*yes));
                parts.push(leaf("COLON", *colon));
                parts.extend(self.expression(*no));
                vec![token("QUESTION", *question, parts)]
            }
            _ => self.unknown(),
        }
    }

    fn cast(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let mut parts = Vec::new();
        let mut is_type = true;
        for child in &children[1..] {
            match child.kind() {
                "&" if is_type => parts.push(leaf("TYPE_EXTENSION_AND", *child)),
                ")" => {
                    is_type = false;
                    parts.push(leaf("RPAREN", *child));
                }
                _ if is_type => parts.push(self.type_token(*child)),
                _ => parts.extend(self.expression(*child)),
            }
        }
        vec![token("TYPECAST", children[0], parts)]
    }

    /// `object . name`, where the object may be `super` or `Outer.super`: each dot holds what is before it.
    fn dotted(&self, children: &[Node]) -> Vec<Draft> {
        let mut parts: Vec<Draft> = Vec::new();
        let mut dot: Option<Node> = None;
        for child in children {
            match (child.kind(), dot) {
                (".", None) => dot = Some(*child),
                (".", Some(before)) => {
                    parts = vec![token("DOT", before, std::mem::take(&mut parts))];
                    dot = Some(*child);
                }
                ("type_arguments", _) => parts.push(self.type_arguments(*child)),
                _ => parts.extend(self.expression(*child)),
            }
        }
        match dot {
            Some(dot) => vec![token("DOT", dot, parts)],
            None => parts,
        }
    }

    fn access(&self, node: Node) -> Vec<Draft> {
        self.dotted(&kids(node))
    }

    fn class_literal(&self, node: Node) -> Vec<Draft> {
        match kids(node).as_slice() {
            [class, dot, word] => {
                let mut parts = self.type_parts(*class);
                // The brackets of a dotted name belong to the name.
                if parts.first().is_some_and(|name| name.kind == "DOT") {
                    let brackets = parts.split_off(1);
                    parts[0].kids.extend(brackets);
                }
                parts.push(leaf("LITERAL_CLASS", *word));
                vec![token("DOT", *dot, parts)]
            }
            _ => self.unknown(),
        }
    }

    fn element(&self, node: Node) -> Vec<Draft> {
        match kids(node).as_slice() {
            [array, open, index, close] => {
                let mut parts = self.expression(*array);
                parts.push(self.wrapped(*index));
                parts.push(leaf("RBRACK", *close));
                vec![token("INDEX_OP", *open, parts)]
            }
            _ => self.unknown(),
        }
    }

    fn call(&self, node: Node) -> Vec<Draft> {
        // A long chain of calls nests to the left, deeper than a call for each link could go.
        let mut chain = Vec::new();
        let mut children = kids(node);
        while children.first().is_some_and(|first| first.kind() == "method_invocation") && children.len() > 2 {
            let inner = kids(children[0]);
            chain.push(std::mem::replace(&mut children, inner));
        }
        let mut parts = self.called(&children, None);
        while let Some(children) = chain.pop() {
            parts = self.called(&children, Some(parts));
        }
        parts
    }

    fn called(&self, children: &[Node], object: Option<Vec<Draft>>) -> Vec<Draft> {
        let Some((arguments, name)) = children.split_last() else { return self.unknown() };
        let mut parts = match object {
            None => self.dotted(name),
            Some(mut object) => {
                let mut rest = self.dotted(&name[2..]);
                object.append(&mut rest);
                vec![token("DOT", name[1], object)]
            }
        };
        let (open, mut inside) = self.arguments(*arguments);
        parts.append(&mut inside);
        vec![token("METHOD_CALL", open, parts)]
    }

    /// The opening parenthesis of an argument list, and its ELIST and RPAREN.
    pub fn arguments<'t>(&self, node: Node<'t>) -> (Node<'t>, Vec<Draft>) {
        let children = kids(node);
        let (open, close) = (children[0], children[children.len() - 1]);
        let list = &children[1..children.len() - 1];
        (open, vec![group("ELIST", self.separated(list)), leaf("RPAREN", close)])
    }

    pub fn separated(&self, nodes: &[Node]) -> Vec<Draft> {
        nodes
            .iter()
            .map(|child| if child.kind() == "," { leaf("COMMA", *child) } else { self.wrapped(*child) })
            .collect()
    }

    fn reference(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let Some(colons) = children.iter().position(|child| child.kind() == "::") else { return self.unknown() };
        let mut parts = match &children[..colons] {
            [object] if object.kind().ends_with("_type") || object.kind() == "scoped_type_identifier" => {
                self.type_parts(*object)
            }
            object => self.dotted(object),
        };
        for child in &children[colons + 1..] {
            parts.push(match child.kind() {
                "new" => leaf("LITERAL_NEW", *child),
                "type_arguments" => self.type_arguments(*child),
                _ => leaf("IDENT", *child),
            });
        }
        vec![token("METHOD_REF", children[colons], parts)]
    }

    fn creation(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let Some(new) = children.iter().position(|child| child.kind() == "new") else { return self.unknown() };
        let mut parts = Vec::new();
        let mut annotations = Vec::new();
        for child in &children[new + 1..] {
            match child.kind() {
                _ if is_annotation(child) => annotations.push(*child),
                "type_arguments" => parts.push(self.type_arguments(*child)),
                "argument_list" => {
                    let (open, mut inside) = self.arguments(*child);
                    parts.push(leaf("LPAREN", open));
                    parts.append(&mut inside);
                }
                "class_body" => parts.push(self.body(*child)),
                _ => {
                    parts.extend(self.annotations(&annotations));
                    parts.extend(self.type_parts(*child));
                }
            }
        }
        let created = token("LITERAL_NEW", children[new], parts);
        match &children[..new] {
            [] => vec![created],
            [outer, dot] => {
                let mut parts = self.expression(*outer);
                parts.push(created);
                vec![token("DOT", *dot, parts)]
            }
            _ => self.unknown(),
        }
    }

    fn array_creation(&self, node: Node) -> Draft {
        let children = kids(node);
        let mut parts = Vec::new();
        let annotations: Vec<_> = children.iter().copied().filter(is_annotation).collect();
        parts.extend(self.annotations(&annotations));
        for child in children[1..].iter().filter(|child| !is_annotation(child)) {
            match child.kind() {
                "dimensions" | "dimensions_expr" => parts.extend(self.dimensions(*child)),
                "array_initializer" => parts.push(self.array_initializer(*child)),
                _ => parts.extend(self.type_parts(*child)),
            }
        }
        token("LITERAL_NEW", children[0], parts)
    }

    fn lambda(&self, node: Node) -> Draft {
        let children = kids(node);
        let [parameters, arrow, body] = children.as_slice() else {
            self.unknown();
            return leaf("LAMBDA", node);
        };
        let mut parts = match parameters.kind() {
            "identifier" | "underscore_pattern" => vec![leaf("IDENT", *parameters)],
            _ => self.parameters(*parameters, "PARAMETERS"),
        };
        parts.push(if body.kind() == "block" { self.block(*body) } else { self.wrapped(*body) });
        token("LAMBDA", *arrow, parts)
    }
}
