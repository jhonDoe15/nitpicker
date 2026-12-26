//! Statements and the blocks around them.
mod loops;
mod patterns;
mod switches;
mod tries;

use super::declarations::{Place, TYPE_DECLARATIONS};
use super::{Builder, count, flag, is_code, text};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::children;
use crate::java::fields::Fields;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn block(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "Block", node);
        for kid in children(node) {
            if kid.kind() == ";" || is_code(kid) {
                self.stmt(id, kid);
            }
        }
        self.set_size(id);
    }

    fn stmt(&mut self, parent: u32, node: Node<'t>) {
        match node.kind() {
            "block" | "constructor_body" => self.block(parent, node),
            "local_variable_declaration" => {
                self.local(parent, node, &[]);
            }
            "expression_statement" => {
                let id = self.at(parent, "ExpressionStatement", node);
                if let Some(inner) = code_children(node).first() {
                    self.expr(id, *inner);
                }
            }
            "return_statement" => self.with_expressions(parent, "ReturnStatement", node),
            "throw_statement" => self.with_expressions(parent, "ThrowStatement", node),
            "yield_statement" => self.with_expressions(parent, "YieldStatement", node),
            "assert_statement" => self.with_expressions(parent, "AssertStatement", node),
            "if_statement" => self.if_statement(parent, node),
            "while_statement" | "do_statement" | "for_statement" | "enhanced_for_statement" => {
                self.looped(parent, node);
            }
            "break_statement" => {
                self.labelled(parent, "BreakStatement", node);
            }
            "continue_statement" => {
                self.labelled(parent, "ContinueStatement", node);
            }
            "labeled_statement" => {
                let id = self.labelled(parent, "LabeledStatement", node);
                if let Some(inner) = code_children(node).into_iter().nth(1) {
                    self.stmt(id, inner);
                }
            }
            "synchronized_statement" => self.synchronized(parent, node),
            "try_statement" | "try_with_resources_statement" => self.try_statement(parent, node),
            "switch_expression" => {
                self.switch(parent, node, "SwitchStatement");
            }
            "explicit_constructor_invocation" => self.constructor_invocation(parent, node),
            ";" => {
                self.at(parent, "EmptyStatement", node);
            }
            kind if TYPE_DECLARATIONS.contains(&kind) => {
                let id = self.at(parent, "LocalClassStatement", node);
                self.type_declaration(id, node, Place::Local);
            }
            _ => {}
        }
    }

    /// The statement in a named field of a node, when it has one.
    fn stmt_in(&mut self, parent: u32, node: Node<'t>, field: &'static str) {
        if let Some(part) = node.field(field) {
            self.stmt(parent, part);
        }
    }

    /// The condition of a statement or a switch, without the parentheses it requires.
    fn condition(&mut self, parent: u32, node: Node<'t>) {
        if let Some(condition) = node.field("condition") {
            self.expr(parent, unwrapped(condition));
        }
    }

    /// A statement that is a keyword and expressions.
    fn with_expressions(&mut self, parent: u32, name: &'static str, node: Node<'t>) {
        let id = self.at(parent, name, node);
        for kid in code_children(node) {
            self.expr(id, kid);
        }
    }

    fn if_statement(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "IfStatement", node);
        self.set(id, "Else", flag(node.field("alternative").is_some()));
        self.condition(id, node);
        self.stmt_in(id, node, "consequence");
        self.stmt_in(id, node, "alternative");
    }

    /// A statement with a label or that can name one.
    fn labelled(&mut self, parent: u32, name: &'static str, node: Node<'t>) -> u32 {
        let id = self.at(parent, name, node);
        if let Some(label) = code_children(node).into_iter().find(|kid| kid.kind() == "identifier") {
            self.set(id, "Label", text(self.text(label)));
            self.set(id, "Image", text(self.text(label)));
        }
        id
    }

    fn synchronized(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "SynchronizedStatement", node);
        for kid in code_children(node) {
            if kid.kind() == "block" {
                self.block(id, kid);
            } else {
                self.expr(id, unwrapped(kid));
            }
        }
    }

    /// The call of `this(…)` or `super(…)` in a constructor.
    fn constructor_invocation(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "ExplicitConstructorInvocation", node);
        if let Some(object) = node.field("object") {
            self.expr(id, object);
        }
        self.type_arguments(id, node.field("type_arguments"));
        let arguments = node.field("arguments");
        let given = arguments.map_or(0, |arguments| self.arguments(id, arguments));
        let target = node.field("constructor").map(|part| part.kind());
        self.set(id, "MethodName", text("new"));
        self.set(id, "This", flag(target == Some("this")));
        self.set(id, "Super", flag(target == Some("super")));
        self.set(id, "ArgumentCount", count(given));
    }
}

/// The expression inside the parentheses a statement requires.
fn unwrapped(node: Node<'_>) -> Node<'_> {
    if node.kind() == "parenthesized_expression" {
        code_children(node).first().copied().unwrap_or(node)
    } else {
        node
    }
}
