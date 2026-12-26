//! UnescapedEntity: `<`, `>` and `&` in a doc comment that HTML reads as its own.
use super::super::doc::{Kind, Tree};
use super::super::fixes::Fix;
use super::Documented;
use regex::Regex;
use std::sync::LazyLock;

const CHECK: &str = "UnescapedEntity";
const GENERIC_TYPE: &str = "This looks like a type with type parameters. The < and > characters here will be interpreted \
                            as HTML, which can be avoided by wrapping it in a {@code } tag.";
const ENTITY_IN_CODE: &str = "This HTML entity is invalid. Enclosing the code in this <pre>/<code> tag with a {@code } \
                              block will force Javadoc to interpret HTML literally.";
const ENTITY: &str = "Javadoc is interpreted as HTML, so HTML entities such as &, <, > must be escaped. If this finding \
                      seems wrong (e.g. is within a @code or @literal tag), check whether the tag could be malformed \
                      and not recognised by the compiler.";

static GENERIC: LazyLock<Regex> = LazyLock::new(|| {
    let kind = "[A-Z][a-zA-Z0-9_]*";
    let parameters = "[A-Z][A-Za-z0-9,.& ]+";
    Regex::new(&format!("({kind}<{parameters}>|{kind}<{kind}<{parameters}>>)")).expect("a pattern")
});
static SHOULD_NOT_WRAP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"&[a-zA-Z0-9]+;|&#[0-9]+;|&#x[0-9a-fA-F]+;|\n *\*\s*@|\{@(literal|code)").expect("a pattern")
});

/// A range of file offsets; the upper end belongs to it when `closed`.
#[derive(Clone, Copy)]
struct Range {
    from: usize,
    to: usize,
    closed: bool,
}

impl Range {
    fn contains(&self, point: usize) -> bool {
        self.from <= point && (point < self.to || (self.closed && point == self.to))
    }
    fn intersects(&self, other: &Range) -> bool {
        let from = self.from.max(other.from);
        let to = self.to.min(other.to);
        from < to || (from == to && [self, other].iter().all(|range| range.to != to || range.closed))
    }
}

fn wrap_in_code(region: Range) -> Fix {
    Fix::new().insert(region.from, "{@code ").insert(region.to, "}")
}

/// The places of a doc comment that decide where code can be wrapped in a `{@code}` tag.
#[derive(Default)]
struct Regions {
    /// The insides of `<pre>` and `<code>`.
    pre: Vec<Range>,
    /// Those that hold escapes or tags already, and the tags that take their text literally.
    no_fix: Vec<Range>,
    /// Where the open `<pre>` and `<code>` elements start.
    starts: Vec<usize>,
    /// An element was closed since the last one started.
    after_end: bool,
}

impl Regions {
    fn of(documented: &Documented) -> Self {
        let mut regions = Self::default();
        documented.doc.visit(&mut |tree, _| regions.add(documented, tree));
        regions
    }

    fn add(&mut self, documented: &Documented, tree: &Tree) {
        let source = |place: usize| documented.comment.source_pos(place);
        let name = tree.name.as_str();
        match tree.kind {
            Kind::StartElement if matches!(name, "pre" | "code") => {
                self.starts.extend(source(tree.end_position()));
                self.after_end = false;
            }
            Kind::EndElement if matches!(name, "pre" | "code") => {
                if !self.after_end
                    && let (Some(from), Some(to)) = (self.starts.pop(), source(tree.pos))
                {
                    self.add_element(documented, Range { from, to, closed: true });
                }
                self.after_end = true;
            }
            Kind::Inline if !matches!(name, "link" | "linkplain" | "literal" | "code") => {}
            Kind::Block if name != "see" => {}
            Kind::Inline | Kind::Block => {
                if let (Some(from), Some(to)) = (source(tree.pos), source(tree.end_position())) {
                    self.no_fix.push(Range { from, to, closed: true });
                }
            }
            _ => {}
        }
    }

    fn add_element(&mut self, documented: &Documented, inside: Range) {
        let text = &documented.context.file.text;
        let text = text.get(inside.from..inside.to).unwrap_or_default();
        if SHOULD_NOT_WRAP.is_match(text) {
            self.no_fix.push(inside);
        } else {
            self.pre.push(inside);
        }
    }

    fn around(&self, point: usize) -> Option<Range> {
        self.pre.iter().find(|around| around.contains(point)).copied()
    }
}

/// The texts that look like a type with type arguments.
fn generic_types(documented: &Documented) -> Vec<Range> {
    let text: String = documented.comment.text.iter().collect();
    let source = |byte: usize| documented.comment.source_pos(text[..byte].chars().count());
    GENERIC
        .find_iter(&text)
        .filter_map(|found| {
            Some(Range {
                from: source(found.start())?,
                to: source(found.end())?,
                closed: false,
            })
        })
        .collect()
}

pub fn unescaped_entity(documented: &Documented) {
    let regions = Regions::of(documented);
    let generics = generic_types(documented);
    let report = |at: usize, text: &str, fix: Fix| {
        documented
            .context
            .report_fixed(CHECK, documented.node, at, text, &[fix]);
    };
    let mut emitted: Vec<Range> = Vec::new();
    for range in &generics {
        if !emitted
            .iter()
            .chain(&regions.no_fix)
            .any(|other| other.intersects(range))
        {
            let region = regions.around(range.from).unwrap_or(*range);
            emitted.push(region);
            report(range.from, GENERIC_TYPE, wrap_in_code(region));
        }
    }
    documented.doc.visit(&mut |tree, _| {
        let entity = match tree.name.as_str() {
            _ if tree.kind != Kind::Erroneous => return,
            "&" => "&amp;",
            "<" => "&lt;",
            ">" => "&gt;",
            _ => return,
        };
        let Some(start) = documented.comment.source_pos(tree.pos) else {
            return;
        };
        if emitted.iter().any(|range| range.contains(start)) {
            return;
        }
        if let Some(around) = regions.around(start) {
            if !emitted.iter().any(|range| range.intersects(&around)) {
                emitted.push(around);
                report(start, ENTITY_IN_CODE, wrap_in_code(around));
            }
        } else if generics.iter().any(|range| range.contains(start)) {
            report(start, ENTITY, documented.replace(tree, entity));
        }
    });
}
