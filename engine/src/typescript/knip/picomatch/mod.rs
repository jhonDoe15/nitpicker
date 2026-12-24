//! picomatch 4.0.7 (MIT), as knip and tinyglobby call it on POSIX: the regular expression source it builds for a glob,
//! token for token, and its matcher, which runs that source with JavaScript's regular expression semantics. A glob or
//! path this port cannot answer for exactly (characters outside the Basic Multilingual Plane, brace ranges `new RegExp`
//! might reject, a source the JavaScript matcher does not cover) answers `None`.
mod fast;
mod parse;
mod quick;
pub mod scan;

#[cfg(test)]
mod tests;

use crate::typescript::js_regex::{JsRegex, is_valid};
pub use parse::js_trim;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Options {
    pub dot: bool,
    /// picomatch's `posix: true` (tinyglobby passes it): `[!a]` is a negated class.
    pub posix: bool,
    pub fastpaths: bool,
}

impl Options {
    pub fn new(dot: bool, posix: bool) -> Options {
        Options { dot, posix, fastpaths: true }
    }
}

/// `picomatch.makeRe(glob, options).source`.
pub fn make_re(glob: &str, opts: Options) -> Option<String> {
    if glob.is_empty() || glob.contains('\0') || glob.chars().any(|char| u32::from(char) > 0xFFFF) {
        return None;
    }
    let mut parsed = None;
    if opts.fastpaths && (glob.starts_with('.') || glob.starts_with('*')) {
        parsed = fast::fastpaths(glob, opts).map(|output| (output, false));
    }
    let (output, negated) = match parsed {
        Some(parsed) => parsed,
        None => parse::parse(glob, opts)?,
    };
    let source = format!("^(?:{output})$");
    Some(if negated { format!("^(?!{source}).*$") } else { source })
}

/// One glob as picomatch's matcher reads it: a path equal to the glob matches,
/// otherwise the regular expression decides.
#[derive(Clone)]
pub struct Matcher(Rc<Compiled>);

struct Compiled {
    glob: String,
    regex: Expression,
}

enum Expression {
    /// With the source, for the paths that `Quick` leaves to the JavaScript matcher.
    Quick(quick::Quick, String, OnceCell<Option<JsRegex>>),
    Full(JsRegex),
    /// `new RegExp` rejects the source, which picomatch takes for an expression that matches nothing.
    Invalid,
}

impl Expression {
    fn new(source: String) -> Option<Expression> {
        if let Some(quick) = quick::Quick::new(&source) {
            return Some(Expression::Quick(quick, source, OnceCell::new()));
        }
        if is_valid(&source, "") { JsRegex::new(&source, "").map(Expression::Full) } else { Some(Expression::Invalid) }
    }

    fn is_match(&self, path: &str) -> Option<bool> {
        let full = |regex: &JsRegex| regex.test(&path.encode_utf16().collect::<Vec<u16>>());
        match self {
            Expression::Quick(quick, source, regex) => {
                quick.is_match(path).or_else(|| regex.get_or_init(|| JsRegex::new(source, "")).as_ref().and_then(full))
            }
            Expression::Full(regex) => full(regex),
            Expression::Invalid => Some(false),
        }
    }
}

thread_local! {
    /// The globs read so far: a workspace's ignore globs are asked for again by every glob and every knip config.
    static KNOWN: RefCell<HashMap<(String, Options), Option<Matcher>>> = RefCell::default();
}

impl Matcher {
    pub fn new(glob: &str, opts: Options) -> Option<Matcher> {
        let key = (glob.to_string(), opts);
        if let Some(known) = KNOWN.with_borrow(|known| known.get(&key).cloned()) {
            return known;
        }
        let regex = make_re(glob, opts).and_then(Expression::new);
        let matcher = regex.map(|regex| Matcher(Rc::new(Compiled { glob: glob.to_string(), regex })));
        KNOWN.with_borrow_mut(|known| known.insert(key, matcher.clone()));
        matcher
    }

    pub fn is_match(&self, path: &str) -> Option<bool> {
        if path.is_empty() {
            return Some(false);
        }
        if path == self.0.glob { Some(true) } else { self.0.regex.is_match(path) }
    }
}

/// `picomatch(globs, { ...options, ignore })`: any glob matches and no ignore glob does.
pub struct Set {
    globs: Vec<Matcher>,
    ignore: Vec<Matcher>,
}

impl Set {
    pub fn new<S: AsRef<str>>(globs: &[S], ignore: &[S], opts: Options) -> Option<Set> {
        let build = |list: &[S]| list.iter().map(|glob| Matcher::new(glob.as_ref(), opts)).collect::<Option<Vec<_>>>();
        Some(Set { globs: build(globs)?, ignore: build(ignore)? })
    }

    pub fn is_match(&self, path: &str) -> Option<bool> {
        if !any(&self.globs, path)? {
            return Some(false);
        }
        Some(!any(&self.ignore, path)?)
    }
}

fn any(matchers: &[Matcher], path: &str) -> Option<bool> {
    for matcher in matchers {
        if matcher.is_match(path)? {
            return Some(true);
        }
    }
    Some(false)
}

/// `typescript-knip-picomatch`: one JSON request per stdin line, `{"glob", "dot", "posix", "paths"}`, answered with
/// `{"source", "matches"}` (`null` where this port cannot answer).
pub fn run_lines() {
    use std::io::BufRead;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap_or_else(|problem| crate::cli::fail(&format!("typescript-knip-picomatch: {problem}")));
        let request: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        let glob = request["glob"].as_str().unwrap_or("");
        let opts = Options::new(request["dot"].as_bool().unwrap_or(false), request["posix"].as_bool().unwrap_or(false));
        let matcher = Matcher::new(glob, opts);
        let paths = request["paths"].as_array().cloned().unwrap_or_default();
        let matches: Vec<Option<bool>> =
            paths.iter().map(|path| matcher.as_ref().and_then(|m| m.is_match(path.as_str().unwrap_or("")))).collect();
        println!("{}", serde_json::json!({ "source": make_re(glob, opts), "matches": matches }));
    }
}

/// picomatch's string helpers.
pub(super) mod chars {
    const SPECIAL: &str = "-*+?.^${}(|)[]";

    pub fn has_regex_chars(text: &str) -> bool {
        text.chars().any(|char| SPECIAL.contains(char))
    }

    pub fn escape_regex(text: &str) -> String {
        let mut out = String::new();
        for char in text.chars() {
            if SPECIAL.contains(char) {
                out.push('\\');
            }
            out.push(char);
        }
        out
    }

    /// `utils.escapeLast`.
    pub fn escape_last(input: &str, char: char, last: Option<usize>) -> String {
        let chars: Vec<char> = input.chars().collect();
        let upto = last.map_or(chars.len(), |last| (last + 1).min(chars.len()));
        let Some(index) = chars[..upto].iter().rposition(|c| *c == char) else { return input.to_string() };
        if index > 0 && chars[index - 1] == '\\' {
            return escape_last(input, char, Some(index - 1));
        }
        let mut out: String = chars[..index].iter().collect();
        out.push('\\');
        out.extend(&chars[index..]);
        out
    }

    pub fn globstar(dot: bool) -> String {
        let ahead = if dot { "\\.{1,2}(?:\\/|$)" } else { "\\." };
        format!("(?:(?:(?!(?:^|\\/){ahead}).)*?)")
    }

    /// `text = text.slice(0, -count)` with JavaScript's lengths (and `slice(0, -0)` empty).
    pub fn cut(text: &mut String, count: usize) {
        let units: Vec<u16> = text.encode_utf16().collect();
        let keep = if count == 0 { 0 } else { units.len().saturating_sub(count) };
        *text = String::from_utf16_lossy(&units[..keep]);
    }

    /// `text.slice(0, count)` with JavaScript's lengths.
    pub fn head(text: &str, count: usize) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        String::from_utf16_lossy(&units[..count.min(units.len())])
    }
}
