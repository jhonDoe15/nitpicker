use crate::typescript::ParsedFile;
use oxc_ast::ast::{
    AssignmentTargetPropertyIdentifier, BindingProperty, JSXElement, JSXFragment, ObjectProperty, Program,
    ReturnStatement, TSTypeAnnotation, TSTypeParameterInstantiation,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Kind;
use oxc_span::{GetSpan, Span};
use oxc_syntax::symbol::SymbolId;
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

#[derive(Default)]
pub struct Marks {
    types: Vec<Span>,
    shorthand: BTreeSet<u32>,
    bare_returns: BTreeSet<u32>,
    returns: Vec<u32>,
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

    fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
        self.returns.push(statement.span.start);
        if statement.argument.is_none() {
            self.bare_returns.insert(statement.span.start);
        }
        walk::walk_return_statement(self, statement);
    }

    fn visit_assignment_target_property_identifier(&mut self, property: &AssignmentTargetPropertyIdentifier<'a>) {
        self.shorthand.insert(property.binding.span.start);
        walk::walk_assignment_target_property_identifier(self, property);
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

impl Marks {
    pub fn read(program: &Program) -> Marks {
        let mut marks = Marks::default();
        marks.visit_program(program);
        marks.types.sort_by_key(|span| span.start);
        marks.types.dedup_by(|next, held| {
            let nested = next.start < held.end;
            if nested {
                held.end = held.end.max(next.end);
            }
            nested
        });
        marks
    }

    pub fn returns_in(&self, span: Span) -> bool {
        self.returns.iter().any(|at| span.start <= *at && *at < span.end)
    }

    fn typed(&self, at: u32) -> bool {
        let after = self.types.partition_point(|held| held.start <= at);
        after.checked_sub(1).is_some_and(|before| at < self.types[before].end)
    }
}

#[derive(Clone)]
pub enum Piece {
    Text(String),
    Own(SymbolId),
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn literal(names: &Names, kind: Kind, written: &str) -> String {
    if !matches!(kind, Kind::Str | Kind::NoSubstitutionTemplate | Kind::TemplateHead) {
        return written.to_string();
    }
    let text = if kind == Kind::Str {
        format!("\"{}", &written[1..written.len() - 1])
    } else {
        written.to_string()
    };
    let relative = written
        .get(1..)
        .is_some_and(|rest| rest.starts_with("./") || rest.starts_with("../"));
    if relative {
        format!("{}|{text}", folder(&names.file))
    } else {
        text
    }
}

pub struct Names {
    pub uses: std::collections::BTreeMap<u32, SymbolId>,
    pub modules: HashMap<SymbolId, String>,
    /// The path of the file in the project.
    pub file: String,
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
        if marks.typed(start) || token.kind() == Kind::Eof {
            continue;
        }
        let written = file.slice(start, token.end());
        let Some(&symbol) = names.uses.get(&start) else {
            out.push(Piece::Text(literal(names, token.kind(), written)));
            if marks.bare_returns.contains(&start) {
                out.push(Piece::Text(";".to_string()));
            }
            continue;
        };
        if marks.shorthand.contains(&start) {
            out.push(Piece::Text(format!("{written}:")));
        }
        out.push(if own(symbol) {
            Piece::Own(symbol)
        } else {
            Piece::Text(
                names
                    .modules
                    .get(&symbol)
                    .cloned()
                    .unwrap_or_else(|| written.to_string()),
            )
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
                    let _ = write!(out, "\u{1e}{}", numbers.entry(symbol).or_insert(next));
                }
            }
            out.push('\u{1f}');
        }
        out.push('\u{1d}');
    }
    out
}
