//! Whether a file says that a program wrote it, as `shared/conventions/generated/generator-marker.mts` reads it.
use crate::project::js_trim;
use crate::project::patterns::js_regex;
use regex::Regex;
use serde::Deserialize;
use std::sync::LazyLock;

const MARKER_LINES: usize = 5;
const HEADER_LINES: usize = 200;
const BLOCK_START: &str = "/*";
const BLOCK_END: &str = "*/";
const QUOTES: [&str; 2] = ["\"\"\"", "'''"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    source: String,
    any_case: bool,
    unless: Option<String>,
}

#[derive(Deserialize)]
struct Texts {
    markers: Vec<String>,
    headers: Vec<Header>,
}

struct Generators {
    marker: Regex,
    headers: Vec<(Regex, Option<Regex>)>,
}

static GENERATORS: LazyLock<Generators> = LazyLock::new(|| {
    let texts = include_str!("../../../../../shared/limits/generator-texts.json");
    let texts: Texts = serde_json::from_str(texts).expect("the texts of generators");
    Generators {
        marker: js_regex(&texts.markers.join("|"), true),
        headers: (texts.headers.iter())
            .map(|header| {
                let unless = header.unless.as_deref().map(|veto| js_regex(veto, header.any_case));
                (js_regex(&header.source, header.any_case), unless)
            })
            .collect(),
    }
});
static GENERATED: LazyLock<Regex> = LazyLock::new(|| js_regex("generated", true));

pub fn has_marker(text: &str) -> bool {
    let head = text
        .match_indices('\n')
        .nth(MARKER_LINES - 1)
        .map_or(text, |(end, _)| &text[..end]);
    GENERATORS.marker.is_match(head)
}

/// A line of a comment without the characters that make it one.
fn content(line: &str) -> &str {
    let open = if let Some(rest) = line.strip_prefix('#') {
        Some(rest)
    } else if line.starts_with("//") {
        Some(line.trim_start_matches('/'))
    } else {
        let starred = line.strip_prefix('/').unwrap_or(line);
        starred.starts_with('*').then(|| starred.trim_start_matches('*'))
    };
    js_trim(open.map_or(line, |rest| rest.strip_prefix('!').unwrap_or(rest)))
}

/// The quotes that open a docstring at the start of a line, and what is after them.
fn docstring(line: &str) -> Option<(&'static str, &str)> {
    let bare = line.strip_prefix(['r', 'R', 'u', 'U']).unwrap_or(line);
    QUOTES
        .into_iter()
        .find_map(|quotes| Some((quotes, bare.strip_prefix(quotes)?)))
}

/// Reads the comments and the first docstring at the start of a file.
#[derive(Default)]
struct Reader<'t> {
    header: Vec<&'t str>,
    closing: Option<&'static str>,
    has_docstring: bool,
}

impl<'t> Reader<'t> {
    fn until_closing(&mut self, line: &'t str, closing: &'static str) {
        let end = line.find(closing);
        self.header.push(content(&line[..end.unwrap_or(line.len())]));
        self.closing = end.is_none().then_some(closing);
    }

    /// Whether the line still belongs to the header.
    fn read(&mut self, line: &'t str) -> bool {
        if let Some(closing) = self.closing {
            self.until_closing(line, closing);
        } else if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            self.header.push(content(line));
        } else if let Some(rest) = line.strip_prefix(BLOCK_START) {
            self.until_closing(rest, BLOCK_END);
        } else if let Some((quotes, rest)) = docstring(line).filter(|_| !self.has_docstring) {
            self.has_docstring = true;
            self.until_closing(rest, quotes);
        } else {
            return false;
        }
        true
    }
}

/// Whether a line of the file's first comment says that a generator wrote it, or is one that `also` knows.
pub fn has_header(text: &str, also: impl Fn(&str) -> bool) -> bool {
    let named = GENERATED.is_match(text);
    let mut reader = Reader::default();
    let _ = text
        .split('\n')
        .take(HEADER_LINES)
        .all(|line| reader.read(js_trim(line)));
    let mut said = reader.header.iter().filter(|line| !line.is_empty());
    said.any(|line| {
        also(line)
            || named
                && (GENERATORS.headers.iter()).any(|(header, unless)| {
                    header.is_match(line) && !unless.as_ref().is_some_and(|veto| veto.is_match(line))
                })
    })
}

pub fn is_generated(text: &str) -> bool {
    has_marker(text) || has_header(text, |_| false)
}
