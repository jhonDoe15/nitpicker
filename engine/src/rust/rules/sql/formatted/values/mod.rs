mod callers;
mod checked;
mod names;

use super::assigned;
use super::pieces::{Piece, Reader};
use crate::rust::bindings::{Binding, Bindings, Hint, Typer};
use crate::rust::rules::support::{View, arguments, callee, holder_value, outer_function, receiver};
use callers::{Callers, open_to_others};
use checked::checked;
use names::{generated, holds_no_text};
use std::cell::OnceCell;

const STEPS: usize = 6;

const TEXT_TYPES: &[&str] = &["str", "String", "Cow", "Path", "PathBuf", "OsStr", "OsString"];

const MAKES_TEXT: &[&str] = &["to_string_lossy", "display"];

const HANDS_ON: &[&str] = &[
    "to_string",
    "to_owned",
    "into",
    "clone",
    "as_str",
    "as_ref",
    "borrow",
    "deref",
    "to_str",
    "unwrap",
    "expect",
    "unwrap_or",
    "unwrap_or_default",
    "unwrap_or_else",
    "ok_or",
    "ok_or_else",
    "map_err",
    "into_owned",
    "context",
    "with_context",
    "as_deref",
    "to_path_buf",
    "as_path",
    "trim",
    "trim_start",
    "trim_end",
    "trim_matches",
    "to_lowercase",
    "to_uppercase",
    "to_ascii_lowercase",
    "to_ascii_uppercase",
];

const ESCAPES: &[&str] = &["quote", "escape", "sanitiz", "literal"];

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Fixed,
    Text,
    Unknown,
}

pub struct Sources<'v, 'f> {
    view: &'v View<'f>,
    bindings: &'v Bindings,
    typer: OnceCell<Typer<'v, 'f>>,
    callers: OnceCell<Callers<'f>>,
}

impl<'v, 'f> Sources<'v, 'f> {
    pub fn of(view: &'v View<'f>, bindings: &'v Bindings) -> Sources<'v, 'f> {
        Sources {
            view,
            bindings,
            typer: OnceCell::new(),
            callers: OnceCell::new(),
        }
    }

    pub fn breaks(&self, value: u32, call: u32) -> bool {
        !holds_no_text(self.view.text(value))
            && self.source(value, STEPS) == Source::Text
            && !checked(self.view, self.bindings, value, call)
    }

    fn source(&self, node: u32, steps: usize) -> Source {
        let view = self.view;
        if steps == 0 {
            return Source::Unknown;
        }
        match view.kind(node) {
            "string_literal" | "raw_string_literal" | "integer_literal" | "boolean_literal" => Source::Fixed,
            "reference_expression" | "parenthesized_expression" | "try_expression" | "unary_expression" => view
                .children(node)
                .last()
                .map_or(Source::Unknown, |inner| self.source(*inner, steps)),
            "call_expression" => self.called(node, steps),
            "identifier" => self.held(node, steps),
            "macro_invocation" => self.composed(node, steps),
            "if_expression" | "match_expression" => self.chosen(node),
            "field_expression" if self.told(node) => self.typed(node),
            _ => Source::Unknown,
        }
    }

    fn composed(&self, node: u32, steps: usize) -> Source {
        let pieces = Reader {
            view: self.view,
            bindings: self.bindings,
        }
        .read(node);
        let values = pieces.iter().filter_map(|piece| match piece {
            Piece::Value(value) if *value != node => Some(self.source(*value, steps - 1)),
            Piece::Value(_) => Some(Source::Unknown),
            Piece::Text(_) => None,
        });
        let sources: Vec<Source> = values.collect();
        if sources.contains(&Source::Text) {
            return Source::Text;
        }
        if sources.contains(&Source::Unknown) {
            Source::Unknown
        } else {
            Source::Fixed
        }
    }

    fn called(&self, call: u32, steps: usize) -> Source {
        let view = self.view;
        let name = callee(view, call).unwrap_or_default();
        if ESCAPES.iter().any(|part| name.contains(part)) {
            return Source::Fixed;
        }
        let Some(value) = receiver(view, call) else {
            let given = arguments(view, call).first().copied().filter(|_| name == "from");
            return given.map_or(Source::Unknown, |given| self.source(given, steps - 1));
        };
        if matches!(name, "replace" | "replacen") {
            let kept = arguments(view, call).first().is_some_and(|from| {
                let text = view.text(*from);
                matches!(
                    view.kind(*from),
                    "string_literal" | "raw_string_literal" | "char_literal"
                ) && !["\\'", "\\x27", "\"'"].iter().any(|quote| text.contains(quote))
            });
            return if !kept {
                Source::Fixed
            } else {
                self.source(value, steps - 1)
            };
        }
        let from = self.source(value, steps - 1);
        if MAKES_TEXT.contains(&name) {
            return if from == Source::Fixed { from } else { Source::Text };
        }
        if HANDS_ON.contains(&name) {
            from
        } else {
            Source::Unknown
        }
    }

    fn told(&self, access: u32) -> bool {
        let field = self
            .view
            .field(access, "field")
            .map(|field| self.view.text(field))
            .unwrap_or_default();
        !field.starts_with(|letter: char| letter.is_ascii_digit()) && !generated(self.view, self.bindings, access)
    }

    fn typed(&self, node: u32) -> Source {
        let known = |read: u32| {
            self.bindings
                .resolve(read)
                .map_or(Hint::Unknown, |binding| binding.hint.clone())
        };
        read_hint(&self.typer.get_or_init(|| Typer::new(self.view)).value(node, &known))
    }

    fn held(&self, name: u32, steps: usize) -> Source {
        let view = self.view;
        let Some(binding) = self.bindings.resolve(name) else {
            return Source::Fixed;
        };
        if let Some(assigned) = assigned::last(view, self.bindings, name) {
            let value = view.field(assigned, "right");
            return value.map_or(Source::Unknown, |value| self.source(value, steps - 1));
        }
        let typed = read_hint(&binding.hint);
        if typed == Source::Fixed {
            return typed;
        }
        match view.kind(binding.holder) {
            "parameter" if typed == Source::Text => self.parameter(binding, steps),
            "let_declaration" if typed == Source::Unknown && matches!(binding.hint, Hint::Written(_)) => typed,
            "let_declaration" => {
                let written = view.field(binding.holder, "value");
                written.map_or(Source::Unknown, |value| self.source(value, steps - 1))
            }
            "for_expression" | "closure_parameters" if self.listed(binding.holder, steps) => Source::Fixed,
            _ => typed,
        }
    }

    fn listed(&self, holder: u32, steps: usize) -> bool {
        let view = self.view;
        let Some(mut list) = holder_value(view, holder) else {
            return false;
        };
        while let Some(inner) = match view.kind(list) {
            "reference_expression" => view.children(list).last().copied(),
            "call_expression" => receiver(view, list),
            _ => None,
        } {
            list = inner;
        }
        self.literals(list, steps)
    }

    fn literals(&self, list: u32, steps: usize) -> bool {
        let view = self.view;
        let all = |list: u32| {
            view.children(list).iter().all(|item| match view.kind(*item) {
                "tuple_expression" | "array_expression" | "reference_expression" if steps > 0 => {
                    self.literals(*item, steps - 1)
                }
                _ => self.source(*item, steps) == Source::Fixed,
            })
        };
        match view.kind(list) {
            "array_expression" | "tuple_expression" | "reference_expression" => all(list),
            "macro_invocation" if view.text(list).starts_with("vec!") => view
                .children(list)
                .iter()
                .filter(|child| view.kind(**child) == "token_tree")
                .all(|items| all(*items)),
            "identifier" => match self.bindings.resolve(list) {
                None => true,
                Some(held) => view
                    .field(held.holder, "value")
                    .is_some_and(|value| steps > 0 && value != list && self.literals(value, steps - 1)),
            },
            _ => false,
        }
    }

    fn chosen(&self, node: u32) -> Source {
        let text = self
            .view
            .below(node)
            .any(|inner| matches!(self.view.kind(inner), "string_literal" | "raw_string_literal"));
        if text { Source::Fixed } else { Source::Unknown }
    }

    fn parameter(&self, binding: &Binding, steps: usize) -> Source {
        let view = self.view;
        let closed = outer_function(view, binding.holder).filter(|function| !open_to_others(view, *function));
        let Some(function) = closed else { return Source::Text };
        let callers = self.callers.get_or_init(|| Callers::of(view));
        let given = callers.given(view, function, binding.holder).unwrap_or_default();
        let fixed = !given.is_empty()
            && given
                .iter()
                .all(|given| self.source(*given, steps - 1) == Source::Fixed);
        if fixed { Source::Fixed } else { Source::Text }
    }
}

fn read_hint(hint: &Hint) -> Source {
    match hint {
        Hint::Written(text) if text.contains("'static") => Source::Fixed,
        Hint::Written(text) => {
            let base = crate::rust::bindings::base(text);
            let extractor = base == "Path" && text.contains('<');
            if TEXT_TYPES.contains(&base) && !extractor {
                Source::Text
            } else {
                Source::Unknown
            }
        }
        _ => Source::Unknown,
    }
}
