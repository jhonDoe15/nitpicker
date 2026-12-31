use super::Visitor;
use crate::java::formatter::doc::{AsLast, Manner, Opening, ZERO};
use crate::java::formatter::syntax::{Child, Node, NodeKind};

impl<'t> Visitor<'_, 't> {
    pub fn annotation(&mut self, name: &Child<'t>, arguments: &[Node<'t>]) {
        if let [value] = arguments
            && !matches!(value.kind, NodeKind::Assign("=", ..))
        {
            let is_array = matches!(value.kind, NodeKind::NewArray { .. });
            self.open_value(is_array, AsLast::Inner);
            self.token("@");
            self.scan(name);
            self.token("(");
            if !is_array {
                self.builder.unified("");
            }
            self.annotation_value(value);
            self.builder.close();
            self.token(")");
            return;
        }
        self.builder.open(ZERO);
        self.token("@");
        self.scan(name);
        if arguments.is_empty() {
            if self.builder.peek() == "(" {
                self.token("(");
                self.token(")");
            }
            self.builder.close();
            return;
        }
        self.builder.open(self.plus(4));
        self.token("(");
        self.builder.unified("");
        let is_array = |node: &Node| matches!(node.kind, NodeKind::NewArray { of_type: None, .. });
        let has_array = arguments
            .iter()
            .any(|node| matches!(&node.kind, NodeKind::Assign(_, _, value) if is_array(value)));
        for (at, argument) in arguments.iter().enumerate() {
            if at > 0 {
                self.token(",");
                if has_array {
                    self.builder.forced();
                } else {
                    self.builder.unified(" ");
                }
            }
            self.annotation_argument(argument);
        }
        self.token(")");
        self.builder.close();
        self.builder.close();
    }

    fn open_value(&mut self, is_array: bool, as_last: AsLast) {
        let indent = if is_array { ZERO } else { self.plus(4) };
        let manner = Manner::BreakLast { keeps_indent: true };
        self.builder.open(Opening::new(indent, manner, as_last));
    }

    fn annotation_argument(&mut self, argument: &Node<'t>) {
        let NodeKind::Assign(_, name, value) = &argument.kind else {
            return self.annotation_value(argument);
        };
        let is_array = matches!(value.kind, NodeKind::NewArray { .. });
        self.open_value(is_array, AsLast::Simple);
        self.scan(name);
        self.builder.space();
        self.token("=");
        if is_array {
            self.builder.space();
        } else {
            self.builder.unified(" ");
        }
        self.annotation_value(value);
        self.builder.close();
    }

    fn annotation_value(&mut self, value: &Node<'t>) {
        match value.kind {
            NodeKind::NewArray { .. } => self.new_array(value, true),
            _ => self.scan(value),
        }
    }
}
