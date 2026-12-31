//! What holds the largest number across the project: the variables, fields, parameters and methods it reaches.
use super::values::{Place, accessor_name, value_kind};
use crate::java::members::angle_step;
use crate::java::review::source::{At, Frame, Source, Span};
use rustc_hash::FxHashMap;

/// How often what one pass found is carried on through the project.
const ROUNDS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberKind {
    Int,
    Long,
}

type Kinds = FxHashMap<String, NumberKind>;

/// A name keeps the first kind found for it.
#[derive(Default)]
pub struct Carriers {
    /// By file and method: the variables and parameters.
    methods: Vec<Vec<Kinds>>,
    /// By file and method: the page size it asks for.
    page_sizes: FxHashMap<(usize, usize), NumberKind>,
    /// By file: the fields.
    files: Vec<Kinds>,
    /// The fields of all files and the methods that return such a value.
    fields: Kinds,
    /// The Kotlin properties outside of types.
    top_level: Kinds,
    size: usize,
}

/// An argument that a call passes on, by its place or by its name.
struct Mark<'a> {
    callee: &'a str,
    argument: Argument<'a>,
    kind: NumberKind,
}

enum Argument<'a> {
    Named(&'a str),
    At { position: usize, count: usize },
}

fn remember(kinds: &mut Kinds, size: &mut usize, name: &str, kind: NumberKind) {
    if !kinds.contains_key(name) {
        kinds.insert(name.to_string(), kind);
        *size += 1;
    }
}

impl Carriers {
    pub fn in_method(&self, file: usize, frame: usize, name: &str) -> Option<NumberKind> {
        self.methods[file][frame].get(name).copied()
    }

    pub fn page_size(&self, file: usize, frame: usize) -> Option<NumberKind> {
        self.page_sizes.get(&(file, frame)).copied()
    }

    pub fn in_file(&self, file: usize, name: &str) -> Option<NumberKind> {
        self.files[file].get(name).copied()
    }

    pub fn in_any_file(&self, name: &str) -> Option<NumberKind> {
        self.fields.get(name).copied()
    }

    pub fn at_top_level(&self, name: &str) -> Option<NumberKind> {
        self.top_level.get(name).copied()
    }

    pub fn collect(sources: &[&Source]) -> Carriers {
        let mut carriers = Carriers {
            methods: sources
                .iter()
                .map(|source| vec![Kinds::default(); source.frames.len()])
                .collect(),
            files: vec![Kinds::default(); sources.len()],
            ..Carriers::default()
        };
        let mut methods: FxHashMap<&str, Vec<(usize, usize)>> = FxHashMap::default();
        for (file, source) in sources.iter().enumerate() {
            for (number, frame) in source.frames.iter().enumerate() {
                methods.entry(frame.name).or_default().push((file, number));
            }
        }
        for _ in 0..ROUNDS {
            let before = carriers.size;
            let mut marks = Vec::new();
            for (file, source) in sources.iter().enumerate() {
                carriers.scan(source, file, &mut marks);
            }
            for mark in &marks {
                for (file, number) in methods.get(mark.callee).into_iter().flatten() {
                    carriers.apply(mark, sources[*file], (*file, *number));
                }
            }
            if carriers.size == before {
                break;
            }
        }
        carriers
    }

    fn scan<'a>(&mut self, source: &Source<'a>, file: usize, marks: &mut Vec<Mark<'a>>) {
        for (number, frame) in source.frames.iter().enumerate() {
            self.record_return(source, file, (number, frame));
        }
        for index in 0..source.len() {
            if source.is_name(index) {
                self.record_assignment(source, file, index, marks);
                self.record_call(source, file, index, marks);
            }
        }
    }

    fn record_return(&mut self, source: &Source, file: usize, (number, frame): (usize, &Frame)) {
        let Span { from, to } = frame.body;
        let first = if source.text(from) == "return" { from + 1 } else { from };
        let last = if source.text(to - 1) == ";" { to - 1 } else { to };
        let body = Span::new(first, last);
        if !frame.params.is_empty() || source.has_text(body, |text| text == ";") {
            return;
        }
        let place = Place {
            source,
            file,
            frame: Some(number),
        };
        if let Some(kind) = value_kind(self, &place, body) {
            remember(&mut self.fields, &mut self.size, frame.name, kind);
            remember(&mut self.fields, &mut self.size, &accessor_name(frame.name), kind);
        }
    }

    fn record_assignment<'a>(&mut self, source: &Source<'a>, file: usize, index: At, marks: &mut Vec<Mark<'a>>) {
        let Some(from) = assignment_start(source, index) else {
            return;
        };
        let member = source.text(index - 1) == ".";
        if member && source.text(index - 2) != "this" {
            return;
        }
        let frame = source.frame_at(index);
        let value = Span::new(from, value_end(source, from));
        let Some(kind) = value_kind(self, &Place { source, file, frame }, value) else {
            return;
        };
        let name = source.text(index);
        if is_named_argument(source, index) {
            self.record_named(source, file, (index, kind), marks);
        } else if let (Some(frame), false) = (frame, member) {
            remember(&mut self.methods[file][frame], &mut self.size, name, kind);
        } else {
            remember(&mut self.files[file], &mut self.size, name, kind);
            remember(&mut self.fields, &mut self.size, name, kind);
            if source.opener(index) == -1 {
                remember(&mut self.top_level, &mut self.size, name, kind);
            }
        }
    }

    /// `name = value` between parentheses: the default of a parameter where a method is declared, else an argument.
    fn record_named<'a>(
        &mut self,
        source: &Source<'a>,
        file: usize,
        (index, kind): (At, NumberKind),
        marks: &mut Vec<Mark<'a>>,
    ) {
        let open = source.opener(index);
        let name = source.text(index);
        if let Some(declared) = source.frames.iter().position(|frame| frame.open == open) {
            remember(&mut self.methods[file][declared], &mut self.size, name, kind);
        } else if source.token(open - 1).is_some() {
            marks.push(Mark {
                callee: source.text(open - 1),
                argument: Argument::Named(name),
                kind,
            });
        }
    }

    fn record_call<'a>(&mut self, source: &Source<'a>, file: usize, index: At, marks: &mut Vec<Mark<'a>>) {
        let callee = source.text(index);
        let closing = source.partner(index + 1);
        if source.text(index + 1) != "(" || closing < 0 || is_keyword(callee) {
            return;
        }
        let arguments = source.split(Span::new(index + 2, closing));
        let frame = source.frame_at(index);
        let place = Place { source, file, frame };
        let kinds: Vec<_> = arguments
            .iter()
            .map(|argument| value_kind(self, &place, *argument))
            .collect();
        for (position, kind) in kinds.iter().enumerate() {
            if let Some(kind) = *kind {
                let count = arguments.len();
                marks.push(Mark {
                    callee,
                    argument: Argument::At { position, count },
                    kind,
                });
            }
        }
        let size = match callee {
            "of" => 1,
            "ofSize" => 0,
            _ => return,
        };
        let paged = source.text(index - 1) == "." && matches!(source.text(index - 2), "PageRequest" | "Pageable");
        if let (true, Some(frame), Some(Some(kind))) = (paged, frame, kinds.get(size))
            && !self.page_sizes.contains_key(&(file, frame))
        {
            self.page_sizes.insert((file, frame), *kind);
            self.size += 1;
        }
    }

    fn apply(&mut self, mark: &Mark, source: &Source, (file, number): (usize, usize)) {
        let params = &source.frames[number].params;
        let param = match mark.argument {
            Argument::Named(name) => params.iter().find(|param| param.name == name),
            Argument::At { position, count } => {
                let fits = if source.kotlin {
                    count <= params.len()
                } else {
                    count == params.len()
                };
                fits.then(|| params.get(position)).flatten()
            }
        };
        if let Some(param) = param {
            remember(&mut self.methods[file][number], &mut self.size, param.name, mark.kind);
        }
    }
}

fn is_keyword(text: &str) -> bool {
    matches!(
        text,
        "if" | "for" | "while" | "switch" | "catch" | "synchronized" | "return" | "when" | "fun" | "super" | "this"
    )
}

fn value_end(source: &Source, from: At) -> At {
    let mut last = from;
    for step in source.forward(from) {
        let stops = matches!(source.text(step.index), ";" | "," | ")" | "}" | "]")
            || (step.index > from && source.starts_line(step.index));
        if !step.group && stops {
            return step.index;
        }
        last = step.end;
    }
    last
}

/// Where the value after a Kotlin type starts.
fn typed_value_start(source: &Source, from: At) -> Option<At> {
    let mut angle = 0;
    for step in source.forward(from) {
        let text = source.text(step.index);
        if source.starts_line(step.index) {
            return None;
        }
        angle += angle_step(text);
        if text == "=" {
            return Some(step.index + 1);
        }
        if (!step.group || text == "{") && angle <= 0 && matches!(text, "," | ")" | ";" | "{" | "}") {
            return None;
        }
    }
    None
}

fn assignment_start(source: &Source, index: At) -> Option<At> {
    if source.text(index - 1) == ":" {
        return None;
    }
    match source.text(index + 1) {
        "=" => Some(index + 2),
        ":" if source.kotlin => typed_value_start(source, index + 2),
        _ => None,
    }
}

fn is_named_argument(source: &Source, index: At) -> bool {
    source.kotlin && matches!(source.text(index - 1), "(" | ",") && source.text(source.opener(index)) == "("
}
