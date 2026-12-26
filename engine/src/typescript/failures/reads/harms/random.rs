//! Values that are new each time they are made.
use super::Judge;
use crate::typescript::failures::calls::Called;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::CallExpression;
use oxc_span::Span;

const MAKERS: &[&str] = &[
    "randomUUID",
    "nanoid",
    "randomBytes",
    "uuid",
    "uuidv4",
    "uuidv7",
    "v4",
    "createId",
    "cuid",
    "ulid",
];
const MADE: &[&str] = &["secret", "key", "token", "id", "salt", "password", "uuid", "code"];
/// Makes a function that makes random texts.
const FACTORY: &str = "= customAlphabet(";

fn is_maker(name: &str) -> bool {
    let words = words(name);
    let says = words.first().is_some_and(|word| word == "generate") && words.len() > 1;
    MAKERS.contains(&name) || (says && words.last().is_some_and(|word| MADE.contains(&word.as_str())))
}

/// The names in a file that stand for a function of the factory.
fn made_by_factory(file: &str) -> impl Iterator<Item = &str> {
    file.match_indices(FACTORY)
        .filter_map(|(at, _)| file[..at].split_whitespace().next_back())
}

/// The text calls a function that makes something random.
fn makes_random(text: &str, file: &str) -> bool {
    let names = MAKERS.iter().copied().chain(made_by_factory(file));
    names.into_iter().any(|name| {
        text.match_indices(name).any(|(at, _)| {
            let is_start = !text[..at].ends_with(|before: char| before.is_alphanumeric() || before == '_');
            is_start && text[at + name.len()..].starts_with('(')
        })
    })
}

impl<'b> Judge<'_, 'b> {
    fn is_random(&self, call: &'b CallExpression<'b>) -> bool {
        let name = Called::named(&call.callee).name;
        let file = self.scope.nodes.semantic.source_text();
        if is_maker(&name) || made_by_factory(file).any(|made| made == name) {
            return true;
        }
        let target = self
            .scope
            .target(&call.callee)
            .and_then(|key| self.scope.files.text(&key));
        target.is_some_and(|(text, file)| makes_random(&text, &file.text))
    }

    fn has_random(&self, region: Span, own: Span) -> bool {
        self.scope.nodes.within(region).any(|(_, kind)| match kind {
            AstKind::CallExpression(inner) => inner.span != own && self.is_random(inner),
            _ => false,
        })
    }

    /// The call stores a value that is new each time.
    pub(super) fn gives_random(&self, call: &'b CallExpression<'b>) -> bool {
        let nodes = self.scope.nodes;
        self.has_random(call.span, call.span)
            || nodes.names(call.span).any(|name| {
                let value = nodes.declarator(name).and_then(|variable| variable.init.as_ref());
                value.is_some_and(|value| self.has_random(oxc_span::GetSpan::span(value), call.span))
            })
    }
}
