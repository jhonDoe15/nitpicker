//! Whether the object of a call is of the class that the calling method is in, as far as the file declares it.
use crate::java::review::source::{At, Source, Span, index_of};
use crate::java::tokens::Kind;

const TYPE_SPAN: At = 6;
const CLASS_HEADER: At = 30;

struct OwnClass<'a> {
    name: &'a str,
    scope: Span,
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

fn is_type_name(text: &str) -> bool {
    text.bytes().all(is_word) && text.bytes().next().is_some_and(|first| !first.is_ascii_digit())
}

fn is_package_part(text: &str) -> bool {
    text.bytes().all(is_word)
        && text
            .bytes()
            .next()
            .is_some_and(|first| first.is_ascii_lowercase() || first == b'_')
}

fn is_type_token(source: &Source, index: At) -> bool {
    source.token(index).is_some_and(|token| {
        token.kind == Kind::Identifier || matches!(token.text, "<" | ">" | "," | "[" | "]" | "?" | "." | "&")
    })
}

/// Whether a name is declared in a scope with a type that names a class.
fn is_declared_as(source: &Source, name: &str, class: &str, scope: Span) -> bool {
    let places = scope.from..scope.from + index_of(source.slice(scope).len());
    places.into_iter().any(|index| {
        if source.text(index) != name || source.text(index - 1) == "." {
            return false;
        }
        if source.text(index + 1) == ":" {
            return source.has_text(Span::new(index + 2, index + 2 + TYPE_SPAN), |text| text == class);
        }
        ((index - TYPE_SPAN).max(0)..index)
            .rev()
            .take_while(|at| is_type_token(source, *at))
            .any(|at| source.text(at) == class)
    })
}

fn class_at<'a>(source: &Source<'a>, open: At) -> Option<OwnClass<'a>> {
    let start = (open - CLASS_HEADER).max(0);
    let keyword =
        (start..open).rfind(|at| matches!(source.text(*at), "class" | "object" | "record" | "enum" | "interface"))?;
    let named = keyword + 1 < open && is_type_name(source.text(keyword + 1));
    let accessed = keyword > start && source.text(keyword - 1) == ".";
    (named && !accessed && source.text(open) == "{").then(|| OwnClass {
        name: source.text(keyword + 1),
        scope: Span::new(keyword, source.partner(open) + 1),
    })
}

/// The object whose elements a lambda takes as `receiver`: `items` for `items.each { item -> ... }`.
fn lambda_owner<'a>(source: &Source<'a>, open: At, receiver: &str) -> Option<&'a str> {
    let own = receiver == "it" || (source.text(open + 1) == receiver && source.text(open + 2) == "->");
    (source.text(open) == "{" && own && source.text(open - 2) == ".").then(|| source.text(open - 3))
}

fn element_sources<'a>(source: &Source<'a>, index: At, receiver: &str) -> Vec<&'a str> {
    let lambdas = source
        .openers(index)
        .filter_map(|open| lambda_owner(source, open, receiver));
    let mut found: Vec<&str> = lambdas.collect();
    let looped = (0..index).find(|at| source.text(*at) == receiver && source.text(at + 1) == "in");
    found.extend(looped.map(|at| source.text(at + 2)));
    found
}

/// Whether the dotted name before a call is the path of the class around it.
fn names_owner(source: &Source, index: At, classes: &[OwnClass]) -> bool {
    let mut at = index - 2;
    for owner in classes {
        if source.text(at) != owner.name {
            return false;
        }
        if source.text(at - 1) != "." {
            return true;
        }
        at -= 2;
    }
    !classes.is_empty() && is_package_part(source.text(at))
}

pub fn is_same_class(source: &Source, index: At, caller: usize) -> bool {
    if !source.is_name(index - 2) {
        return false;
    }
    let receiver = source.text(index - 2);
    let qualified = source.text(index - 3) == ".";
    let classes: Vec<OwnClass> = source
        .openers(source.frames[caller].open)
        .filter_map(|open| class_at(source, open))
        .collect();
    if source.kotlin && (qualified || classes.iter().any(|class| class.name == receiver)) {
        return !qualified;
    }
    if qualified || classes.first().is_some_and(|class| class.name == receiver) {
        return names_owner(source, index, &classes);
    }
    let owners = if source.kotlin {
        &classes[..]
    } else {
        &classes[..classes.len().min(1)]
    };
    owners.iter().any(|OwnClass { name, scope }| {
        is_declared_as(source, receiver, name, *scope)
            || element_sources(source, index, receiver)
                .into_iter()
                .any(|collection| is_declared_as(source, collection, name, *scope))
    })
}
