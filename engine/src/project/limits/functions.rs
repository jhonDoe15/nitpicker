//! The limits of a function: its lines, statements, nesting and parameters. All that is compared is in one file, so
//! the files can be judged side by side.
use super::{LIMITS, Limit, Over};
use crate::project::exceptions::sentence::Entry;
use crate::project::identity::{Occurrences, declaration_line, hash, name_free_hash};
use crate::project::rows::{Anchor, Row};

pub struct Function<'f> {
    pub name: &'f str,
    /// The first and last line, from 1.
    pub start: usize,
    pub end: usize,
    pub lines: usize,
    pub statements: usize,
    pub max_control_nesting: usize,
    pub parameters: usize,
    /// Something else decides the parameters, such as the type the function has to have.
    pub has_fixed_parameters: bool,
}

/// What a language adds for a function over its limits.
#[derive(Clone, Copy, Default)]
pub struct Advice<'a> {
    /// Another way to fewer lines.
    pub lines: Option<&'a str>,
    /// What to mind when code moves out of the function.
    pub split: Option<&'a str>,
}

/// The parts of an identity that come from the code of a function.
struct Digests {
    source: String,
    /// `None` for a function without a text.
    named: Option<[String; 2]>,
}

impl Function<'_> {
    /// The values with their limits, by the names that identities and metrics have for them.
    fn measures(&self) -> [(&'static str, usize, &'static Limit); 4] {
        let limits = &LIMITS.functions;
        [
            ("lines", self.lines, &limits.lines),
            ("statements", self.statements, &limits.statements),
            (
                "maxControlNesting",
                self.max_control_nesting,
                &limits.max_control_nesting,
            ),
            ("parameters", self.parameters, &limits.parameters),
        ]
    }

    fn is_inside(&self, outer: &Function) -> bool {
        let inside = outer.start <= self.start && self.end <= outer.end;
        let narrower = self.end - self.start < outer.end - outer.start;
        let named_below = || {
            self.name
                .strip_prefix(outer.name)
                .is_some_and(|rest| rest.starts_with('.'))
        };
        inside && (narrower || named_below())
    }

    fn digests(&self, lines: &[&str]) -> Digests {
        let end = self.end.min(lines.len());
        let code = lines.get(self.start - 1..end).unwrap_or_default().join("\n");
        Digests {
            source: hash(&code),
            named: (!code.is_empty()).then(|| [hash(declaration_line(&code)), name_free_hash(&code, self.name)]),
        }
    }
}

fn row(path: &str, function: &Function, over: (&str, usize, &Limit), told: (&Digests, usize, Advice)) -> Row {
    let (name, (measure, value, limit), (digests, occurrence, advice)) = (function.name, over, told);
    let is_split = matches!(measure, "lines" | "statements");
    let mut row = Over {
        path,
        identity: format!("function:{name}:occurrence:{occurrence}:source:{}", digests.source),
        key: format!("function:{name}:occurrence:{occurrence}:{measure}"),
        value,
        limit: limit.limit,
        text: &limit.text,
        values: &[("name", name), ("metric", measure)],
        advice: [
            advice.lines.filter(|_| measure == "lines"),
            advice.split.filter(|_| is_split),
        ],
        offered: Entry {
            rule: &limit.rule,
            path,
            function: Some(name),
            ..Entry::default()
        },
    }
    .row()
    .symbol(name)
    .line(function.start);
    if let Some([declaration, nameless]) = &digests.named {
        let key = format!("function:{name}:declaration:{declaration}:{measure}");
        row.ratchet.iter_mut().for_each(|ratchet| {
            ratchet.declaration_key = Some(key.clone());
        });
        row = row.anchor(Anchor {
            key: format!("function:{measure}:text:{nameless}"),
            ..Anchor::default()
        });
    }
    row
}

/// The metrics of a function or class, each a row.
pub fn metrics<'m>(
    (kind, path): (&'m str, &'m str),
    (name, occurrence, line): (&'m str, usize, usize),
    values: &'m [(&'m str, usize)],
) -> impl Iterator<Item = Row> + 'm {
    values.iter().map(move |(metric, value)| {
        let row = Row::descriptive(
            format!("{kind}-structure"),
            path,
            format!("{kind}:{name}:occurrence:{occurrence}:{metric}"),
            format!("{metric} for {name}"),
        );
        let row = row.metric(*metric, *value as f64).line(line);
        if name.is_empty() { row } else { row.symbol(name) }
    })
}

/// The rows of each function of one file, its findings before its metrics. A function inside one with too many lines
/// is not told to be too long itself. The copies of a function in the file are numbered.
pub fn rows(path: &str, text: &str, functions: &[Function], (advice, has_metrics): (Advice, bool)) -> Vec<Row> {
    let long: Vec<&Function> = (functions.iter())
        .filter(|function| function.lines > LIMITS.functions.lines.limit)
        .collect();
    let mut lines = None;
    let (mut named, mut copies) = (Occurrences::default(), Occurrences::default());
    let mut found = Vec::new();
    for function in functions {
        let measures = function.measures();
        let is_judged = |measure: &str| match measure {
            "lines" => !long.iter().any(|outer| function.is_inside(outer)),
            "parameters" => !function.has_fixed_parameters,
            _ => true,
        };
        let over = |(measure, value, limit): &(&str, usize, &Limit)| *value > limit.limit && is_judged(measure);
        let over: Vec<_> = measures.into_iter().filter(over).collect();
        if !over.is_empty() {
            let lines = lines.get_or_insert_with(|| super::files::lines(text));
            let digests = function.digests(lines);
            found.extend(over.into_iter().map(|over| {
                let copy = copies.next(&format!("{}\0{}\0{}", function.name, over.0, digests.source));
                row(path, function, over, (&digests, copy, advice))
            }));
        }
        if has_metrics {
            let values = [
                ("lines", function.lines),
                ("parameters", function.parameters),
                ("statements", function.statements),
                ("maxControlNesting", function.max_control_nesting),
            ];
            let place = (function.name, named.next(function.name), function.start);
            found.extend(metrics(("function", path), place, &values));
        }
    }
    found
}
