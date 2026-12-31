use super::Visitor;
use crate::java::formatter::doc::{Fill, ZERO};
use crate::java::formatter::syntax::{Node, NodeKind};

impl<'t> Visitor<'_, 't> {
    pub fn of_type(&mut self, node: &Node<'t>) {
        match &node.kind {
            NodeKind::Array(_) => self.array_type(node),
            NodeKind::Annotated(annotations, base) => match &base.kind {
                NodeKind::Array(_) => self.array_type(node),
                NodeKind::Select(on, name) => {
                    self.scan(on);
                    self.token(".");
                    self.annotations(annotations, true);
                    self.token(name);
                }
                _ => {
                    self.annotations(annotations, true);
                    self.scan(base);
                }
            },
            NodeKind::Generic(base, arguments) if arguments.is_empty() => {
                self.scan(base);
                self.token("<");
                self.token(">");
            }
            NodeKind::Generic(base, arguments) => {
                self.builder.open(self.plus(4));
                self.scan(base);
                self.token("<");
                self.builder.unified("");
                self.builder.open(ZERO);
                self.list(arguments, ",", Fill::Unified);
                self.builder.close();
                self.builder.close();
                self.token(">");
            }
            NodeKind::Wildcard(bound) => {
                self.builder.open(ZERO);
                self.token("?");
                if let Some((word, bound)) = bound {
                    self.builder.open(self.plus(4));
                    self.builder.space();
                    self.token(word);
                    self.builder.unified(" ");
                    self.scan(bound);
                    self.builder.close();
                }
                self.builder.close();
            }
            NodeKind::Intersection(bounds) => {
                self.builder.open(self.plus(4));
                self.bounds(bounds);
                self.builder.close();
            }
            NodeKind::TypeParameter {
                annotations,
                name,
                bounds,
            } => {
                self.builder.open(ZERO);
                self.annotations(annotations, true);
                self.token(name);
                if !bounds.is_empty() {
                    self.builder.space();
                    self.token("extends");
                    self.builder.open(self.plus(4));
                    self.builder.unified(" ");
                    self.builder.open(self.plus(4));
                    self.bounds(bounds);
                    self.builder.close();
                    self.builder.close();
                }
                self.builder.close();
            }
            _ => self.builder.has_failed = true,
        }
    }

    fn bounds(&mut self, bounds: &[Node<'t>]) {
        for (at, bound) in bounds.iter().enumerate() {
            if at > 0 {
                self.builder.fill(" ");
                self.token("&");
                self.builder.space();
            }
            self.scan(bound);
        }
    }
}
