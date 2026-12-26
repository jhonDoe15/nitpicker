//! A symbol that is used or overridden, and its warning when it is deprecated.
use super::BOTH;
use crate::java::javac::lint::shown::{annotated_parameters, class_shown, method_shown};
use crate::java::javac::lint::{Lint, status};
use crate::java::types::expr::Call;
use crate::java::types::model::Method;
use tree_sitter::Node;

/// The node that uses a symbol, and the line javac gives for it.
#[derive(Clone, Copy)]
pub struct Place<'t> {
    pub line: usize,
    pub node: Node<'t>,
}

/// A deprecated symbol, as javac prints it with its location, and where it is used.
pub struct Deprecated<'t> {
    pub at: Place<'t>,
    pub removal: bool,
    pub symbol: String,
    pub location: String,
}

/// A method or constructor and the class that declares it.
#[derive(Clone, Copy)]
pub struct Found<'a> {
    pub declaring: &'a str,
    pub method: &'a Method,
}

impl<'a> Found<'a> {
    pub fn new(declaring: &'a str, method: &'a Method) -> Found<'a> {
        Found { declaring, method }
    }

    pub fn of(call: &'a Call) -> Found<'a> {
        Found::new(&call.declaring, &call.method)
    }

    /// A use of the method as the resolver gives it; the index's own copy holds its annotations.
    pub fn used(self, lint: &Lint, at: Place, extra: &[String]) {
        let Found { declaring, method } = self;
        let declared = lint.index.get(declaring).and_then(|info| {
            info.methods
                .iter()
                .find(|own| own.name == method.name && own.parameters == method.parameters)
        });
        let method = declared.unwrap_or(method);
        let Some(removal) = status(method.flags, &method.detail.annotations) else {
            return;
        };
        if annotated_parameters(lint.index, declaring, method) {
            return lint.hand_back(BOTH, at.node, "a parameter type javac prints with its annotations");
        }
        let Some(symbol) = method_shown(lint.index, declaring, method, extra) else {
            return lint.hand_back(BOTH, at.node, "parameter types not known");
        };
        let used = Deprecated {
            at,
            removal,
            symbol,
            location: class_shown(lint.index, declaring),
        };
        lint.deprecated_use(&used, declaring);
    }
}
