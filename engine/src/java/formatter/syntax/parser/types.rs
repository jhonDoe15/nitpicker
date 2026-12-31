use super::{PRIMITIVES, Parser};
use crate::java::formatter::syntax::{Child, Node, NodeKind};

/// Puts annotations before the first name of a type, where they stand in the text.
pub fn annotated<'t>(node: Child<'t>, annotations: Vec<Node<'t>>) -> Child<'t> {
    let Some(first) = annotations.first().map(|annotation| annotation.start) else {
        return node;
    };
    let Node { end, kind, start } = *node;
    let kind = match kind {
        NodeKind::Array(element) => NodeKind::Array(annotated(element, annotations)),
        NodeKind::Annotated(own, element) if matches!(element.kind, NodeKind::Array(_)) => {
            NodeKind::Annotated(own, annotated(element, annotations))
        }
        NodeKind::Select(on, name) => NodeKind::Select(annotated(on, annotations), name),
        NodeKind::Generic(on, arguments) => NodeKind::Generic(annotated(on, annotations), arguments),
        kind => NodeKind::Annotated(annotations, Box::new(Node { start, end, kind })),
    };
    Box::new(Node {
        start: first,
        end,
        kind,
    })
}

impl<'t> Parser<'_, 't> {
    pub fn is_primitive(&self) -> bool {
        PRIMITIVES.contains(&self.text())
    }

    pub fn any_type(&mut self) -> Option<Child<'t>> {
        self.deeper(|parser| {
            let annotations = parser.annotations()?;
            let node = parser.plain_type()?;
            Some(annotated(node, annotations))
        })
    }

    /// A type without annotations before it.
    pub fn plain_type(&mut self) -> Option<Child<'t>> {
        let start = self.start();
        let base = self.element_type()?;
        self.dimensions(start, base)
    }

    pub fn element_type(&mut self) -> Option<Child<'t>> {
        let start = self.start();
        if self.is_primitive() {
            let name = self.any_word();
            return Some(self.child(start, NodeKind::Primitive(name)));
        }
        let name = self.name()?;
        let is_restricted = matches!(name, "yield" | "record" | "sealed" | "permits");
        if is_restricted || name == "var" && matches!(self.text(), "<" | "[") {
            return None;
        }
        let mut node = self.child(start, NodeKind::Identifier(name));
        loop {
            if self.is("<") {
                let arguments = self.type_arguments()?;
                node = self.child(start, NodeKind::Generic(node, arguments));
            }
            let is_named = self.is_name_at(self.at + 1) || self.is_at(self.at + 1, "@");
            if !(self.is(".") && is_named) {
                return Some(node);
            }
            self.at += 1;
            let annotations = self.annotations()?;
            let name = self.name()?;
            node = self.child(start, NodeKind::Select(node, name));
            if !annotations.is_empty() {
                node = self.child(start, NodeKind::Annotated(annotations, node));
            }
        }
    }

    /// Wraps a type in the dimensions that follow; the first of them is the outermost.
    pub fn dimensions(&mut self, start: usize, base: Child<'t>) -> Option<Child<'t>> {
        let mut dimensions = Vec::new();
        while let Some(annotations) = self.attempt(|parser| {
            let annotations = parser.annotations()?;
            parser.expect("[")?;
            parser.expect("]")?;
            Some(annotations)
        }) {
            dimensions.push(annotations);
        }
        let end = self.end();
        Some(
            dimensions
                .into_iter()
                .rev()
                .fold(base, |node, annotations| array_of(node, annotations, start, end)),
        )
    }

    /// The type of `Type... name`.
    pub fn spread(&mut self, start: usize, base: Child<'t>) -> Option<Child<'t>> {
        let spread = self.attempt(|parser| {
            let annotations = parser.annotations()?;
            parser.expect("...")?;
            Some(annotations)
        });
        let Some(annotations) = spread else {
            return Some(base);
        };
        Some(array_of(base, annotations, start, self.end()))
    }

    pub fn type_arguments(&mut self) -> Option<Vec<Node<'t>>> {
        self.expect("<")?;
        if self.takes(">") {
            return Some(Vec::new());
        }
        let arguments = self.separated(",", Self::type_argument)?;
        self.takes_one(">").then_some(arguments)
    }

    /// Takes one sign, also where it is the start of a longer operator.
    pub fn takes_one(&mut self, sign: &str) -> bool {
        let is_there = self.text() == sign;
        self.at += usize::from(is_there);
        is_there
    }

    fn type_argument(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let annotations = self.annotations()?;
        if !self.takes("?") {
            return self.any_type().map(|node| *annotated(node, annotations));
        }
        let word = ["extends", "super"].into_iter().find(|word| self.takes(word));
        let bound = match word {
            Some(word) => Some((word, self.any_type()?)),
            None => None,
        };
        let wildcard = self.child(start, NodeKind::Wildcard(bound));
        Some(*annotated(wildcard, annotations))
    }

    pub fn type_parameters(&mut self) -> Option<Vec<Node<'t>>> {
        if !self.takes("<") {
            return Some(Vec::new());
        }
        let parameters = self.separated(",", |parser| {
            let start = parser.start();
            let annotations = parser.annotations()?;
            let name = parser.name()?;
            let mut bounds = Vec::new();
            if parser.takes("extends") {
                bounds = parser.separated("&", |parser| parser.any_type().map(|node| *node))?;
            }
            Some(parser.node(
                start,
                NodeKind::TypeParameter {
                    annotations,
                    name,
                    bounds,
                },
            ))
        })?;
        self.takes_one(">").then_some(parameters)
    }

    pub fn types(&mut self) -> Option<Vec<Node<'t>>> {
        self.separated(",", |parser| parser.any_type().map(|node| *node))
    }

    pub fn types_behind(&mut self, word: &str) -> Option<Vec<Node<'t>>> {
        if self.takes(word) {
            self.types()
        } else {
            Some(Vec::new())
        }
    }
}

fn array_of<'t>(element: Child<'t>, annotations: Vec<Node<'t>>, start: usize, end: usize) -> Child<'t> {
    let array = Box::new(Node {
        start,
        end,
        kind: NodeKind::Array(element),
    });
    if annotations.is_empty() {
        return array;
    }
    Box::new(Node {
        start,
        end,
        kind: NodeKind::Annotated(annotations, array),
    })
}
