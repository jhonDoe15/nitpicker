//! The calls of the methods a Java file declares, and what they pass.
use super::command::{Commands, DEPTH, arguments, parameter_name, parameters};
use crate::git_commands::{Helpers, Word};
use crate::java::helpers::METHODS;
use tree_sitter::Node;

impl<'t> Helpers for Commands<'_, 't> {
    type Place = Node<'t>;
    type Call = Node<'t>;

    fn calls(&self, place: Node<'t>) -> Vec<Node<'t>> {
        let method = self.around(place);
        let Some(name) = method
            .child_by_field_name("name")
            .filter(|_| METHODS.contains(&method.kind()))
        else {
            return Vec::new();
        };
        let taken = parameters(method);
        let spread = taken.last().is_some_and(|last| last.kind() == "spread_parameter");
        let calls = self.calls.get(self.file.text_of(name)).into_iter().flatten();
        let fits = |call: &&Node<'t>| {
            let given = arguments(**call);
            let count = if spread {
                given.len() + 1 >= taken.len()
            } else {
                given.len() == taken.len()
            };
            count
                && given
                    .iter()
                    .zip(&taken)
                    .all(|(argument, parameter)| self.may_take(*argument, *parameter))
        };
        calls.filter(fits).copied().collect()
    }

    fn given(&self, place: Node<'t>, call: Node<'t>, parameter: &str) -> Vec<Word> {
        let taken = parameters(self.around(place));
        let at = taken
            .iter()
            .position(|each| parameter_name(self.file, *each) == parameter);
        let given = arguments(call);
        match at.map(|at| (taken[at].kind(), given.get(at..).unwrap_or_default())) {
            Some(("spread_parameter", rest)) => self.listed(rest),
            Some((_, [first, ..])) => self.list(*first, DEPTH),
            _ => vec![Word::Unknown],
        }
    }

    fn place(&self, call: Node<'t>) -> Node<'t> {
        call
    }
}

impl<'t> Commands<'_, 't> {
    /// Whether a parameter may take an argument, as far as a string literal tells overloads apart.
    fn may_take(&self, argument: Node<'t>, parameter: Node<'t>) -> bool {
        let text = self.file.text_of(parameter);
        argument.kind() != "string_literal"
            || ["String", "CharSequence", "Object"]
                .iter()
                .any(|kind| text.contains(kind))
    }
}
