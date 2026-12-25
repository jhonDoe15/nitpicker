//! What the names around the failed read say about the question it answers.
use super::Judge;
use crate::typescript::failures::calls::Called;
use crate::typescript::failures::reads::follow::Site;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_span::GetSpan;

const SAYS_KNOWN: &[&str] = &["existing", "already", "exists", "duplicate", "exist"];
const SAYS_SENT: &[&str] = &["sent", "already", "delivered", "notified", "emailed"];
const ASKING: &[&str] = &["was", "has", "did", "is", "were"];

fn says(name: &str, known: &[&str]) -> bool {
    words(name).iter().any(|word| known.contains(&word.as_str()))
}

impl Judge<'_, '_> {
    /// The names that the answer of the read is kept under.
    fn names(&self) -> Vec<String> {
        let nodes = self.scope.nodes;
        let region = match &self.entry.site {
            Site::Call(span, _) | Site::Clause { tried: span, .. } => *span,
        };
        let names = nodes.semantic.nodes().iter().filter_map(|node| match node.kind() {
            AstKind::VariableDeclarator(variable) => {
                let is_there = variable.span().contains_inclusive(region) || region.contains_inclusive(variable.span());
                let is_near = nodes.function(node.id()) == Some(self.entry.function);
                variable.id.get_identifier_name().filter(|_| is_there && is_near)
            }
            _ => None,
        });
        names.map(|name| name.to_string()).collect()
    }

    /// The failed read answers whether there is one already, and no name says that it is about something else.
    pub(super) fn says_known(&self, called: &Called) -> bool {
        let names = self.names();
        let read = &self.entry.drop.read.name;
        names
            .iter()
            .any(|name| says(name, SAYS_KNOWN) && !called.is_other_than(name))
            || says(read, SAYS_KNOWN)
    }

    /// The failed read answers whether something went out: `wasEmailSent(id)`.
    pub(super) fn asks_if_sent(&self) -> bool {
        let read = &self.entry.drop.read;
        ASKING.contains(&read.first_word().as_str())
            || says(&read.name, SAYS_SENT)
            || self.names().iter().any(|name| says(name, SAYS_SENT))
    }
}
