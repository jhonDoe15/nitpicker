use crate::typescript::ParsedFile;
use oxc_ast::ast::{
    BindingProperty, JSXElement, JSXFragment, ObjectProperty, TSTypeAnnotation, TSTypeParameterInstantiation,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Kind;
use oxc_span::{GetSpan, Span};
use oxc_syntax::symbol::SymbolId;
use std::collections::{BTreeSet, HashMap};

#[derive(Default)]
pub struct Marks {
    types: Vec<Span>,
    shorthand: BTreeSet<u32>,
    pub markup: Vec<u32>,
}

impl<'a> Visit<'a> for Marks {
    fn visit_ts_type_annotation(&mut self, annotation: &TSTypeAnnotation<'a>) {
        self.types.push(annotation.span);
    }

    fn visit_ts_type_parameter_instantiation(&mut self, types: &TSTypeParameterInstantiation<'a>) {
        self.types.push(types.span);
    }

    fn visit_jsx_element(&mut self, element: &JSXElement<'a>) {
        self.markup.push(element.span.start);
        walk::walk_jsx_element(self, element);
    }

    fn visit_jsx_fragment(&mut self, fragment: &JSXFragment<'a>) {
        self.markup.push(fragment.span.start);
        walk::walk_jsx_fragment(self, fragment);
    }

    fn visit_binding_property(&mut self, property: &BindingProperty<'a>) {
        if property.shorthand {
            self.shorthand.insert(property.value.span().start);
        }
        walk::walk_binding_property(self, property);
    }

    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        if property.shorthand {
            self.shorthand.insert(property.value.span().start);
        }
        walk::walk_object_property(self, property);
    }
}

#[derive(Clone)]
pub enum Piece {
    Text(String),
    Own(SymbolId),
}

pub struct Names {
    pub uses: std::collections::BTreeMap<u32, SymbolId>,
    pub modules: HashMap<SymbolId, String>,
}

pub fn pieces(
    file: &ParsedFile,
    marks: &Marks,
    names: &Names,
    own: &dyn Fn(SymbolId) -> bool,
    span: Span,
) -> Vec<Piece> {
    let first = file.tokens.partition_point(|token| token.start() < span.start);
    let mut out = Vec::new();
    for token in file.tokens[first..].iter().take_while(|token| token.start() < span.end) {
        let start = token.start();
        let typed = marks.types.iter().any(|held| held.start <= start && start < held.end);
        if typed || token.kind() == Kind::Eof {
            continue;
        }
        let written = file.slice(start, token.end());
        let Some(&symbol) = names.uses.get(&start) else {
            let quoted = token.kind() == Kind::Str;
            let text = if quoted { format!("\"{}", &written[1..written.len() - 1]) } else { written.to_string() };
            out.push(Piece::Text(text));
            continue;
        };
        if marks.shorthand.contains(&start) {
            out.push(Piece::Text(format!("{written}:")));
        }
        out.push(if own(symbol) {
            Piece::Own(symbol)
        } else {
            Piece::Text(names.modules.get(&symbol).cloned().unwrap_or_else(|| written.to_string()))
        });
    }
    out
}

pub fn canonical(mut unordered: Vec<Vec<Piece>>, ordered: Vec<Vec<Piece>>) -> String {
    let masked = |pieces: &Vec<Piece>| -> String {
        pieces
            .iter()
            .map(|piece| match piece {
                Piece::Text(text) => text.as_str(),
                Piece::Own(_) => "$",
            })
            .collect::<Vec<_>>()
            .join("\u{1f}")
    };
    unordered.sort_by_cached_key(masked);
    let mut numbers: HashMap<SymbolId, usize> = HashMap::new();
    let mut out = String::new();
    for member in unordered.into_iter().chain(ordered) {
        for piece in member {
            match piece {
                Piece::Text(text) => out.push_str(&text),
                Piece::Own(symbol) => {
                    let next = numbers.len();
                    out.push_str(&format!("\u{1e}{}", numbers.entry(symbol).or_insert(next)));
                }
            }
            out.push('\u{1f}');
        }
        out.push('\u{1d}');
    }
    out
}
