use super::module::{Message, Module, Unread};
use crate::engine::source::SourceFile;
use crate::java::checkstyle::comments::{Range, all_comments, has_wide_character_beside_comment};
use crate::java::checkstyle::layout::line_starts;
use crate::java::checkstyle::report::Report;
use crate::java::java_regex::{BOUNDARY, translated_with_lines};
use fancy_regex::Regex;

const ILLEGAL: Message = Message::new("illegal.regexp", "Line matches the illegal pattern ''{0}''.");
const DUPLICATE: Message = Message::new("duplicate.regexp", "Found duplicate pattern ''{0}''.");
const MISSING: Message = Message::new("required.regexp", "Required pattern ''{0}'' missing in file.");
const LAST: &str = "The error limit has been exceeded, the check is aborting, there may be more unreported errors.";
const EMPTY_LINE: &str = "^$";
const MOST_ERRORS: i64 = 100;
/// Line ends of Java's `^` and `$` that a pattern of the engine does not know.
const OTHER_LINE_ENDS: [char; 3] = ['\u{85}', '\u{2028}', '\u{2029}'];

/// Regexp: a pattern that a file must hold, may hold a number of times, or must not hold.
pub struct Regexp {
    module: Module,
    search: Search,
    is_illegal: bool,
    ignores_comments: bool,
    /// How often the pattern may stand again; a negative number is no limit.
    most_repeats: i64,
    most_errors: i64,
}

impl Regexp {
    pub fn of(module: Module) -> Result<Regexp, Unread> {
        Ok(Regexp {
            search: Search::of(module.text("format").unwrap_or(EMPTY_LINE)).ok_or(Unread)?,
            is_illegal: module.is_on("illegalPattern", false),
            ignores_comments: module.is_on("ignoreComments", false),
            most_repeats: module.number("duplicateLimit", -1).ok_or(Unread)?,
            most_errors: module.number("errorLimit", MOST_ERRORS).ok_or(Unread)?,
            module,
        })
    }

    pub fn find(&self, file: &SourceFile, report: &mut Report) -> bool {
        let Some(matches) = self.search.matches(&file.text) else {
            return false;
        };
        if self.ignores_comments && has_wide_character_beside_comment(&file.text) {
            return false;
        }
        let starts = line_starts(&file.text);
        let comments = if self.ignores_comments {
            all_comments(&file.text)
        } else {
            Vec::new()
        };
        let is_in_comment = |found: &Range| {
            let after = comments.partition_point(|comment| comment.end <= found.start);
            comments.get(after).is_some_and(|comment| comment.start < found.end)
        };
        let (mut errors, mut count) = (0, 0);
        for found in matches.iter().filter(|found| !is_in_comment(found)) {
            if errors >= self.most_errors {
                break;
            }
            count += 1;
            let is_repeat_too_many = self.most_repeats >= 0 && count - 1 > self.most_repeats;
            if self.is_illegal || is_repeat_too_many {
                errors += 1;
                let message = if self.is_illegal { ILLEGAL } else { DUPLICATE };
                self.tell(message, line_of(&file.text, &starts, found.start), errors, report);
            }
        }
        if !self.is_illegal && count == 0 {
            self.tell(MISSING, 1, errors, report);
        }
        true
    }

    fn tell(&self, message: Message, line: usize, errors: i64, report: &mut Report) {
        let named = self.module.text("message").filter(|text| !text.is_empty());
        let named = named.or(self.module.text("format")).unwrap_or(EMPTY_LINE);
        let last = if errors >= self.most_errors { LAST } else { "" };
        let message = self.module.message(message, &[&format!("{last}{named}")]);
        report.at(line, None, &self.module.source("regexp"), message);
    }
}

/// The 1-based line of an offset. The end of a text whose last line does not end counts as the line after it.
fn line_of(text: &str, starts: &[usize], at: usize) -> usize {
    let line = starts.partition_point(|start| *start <= at);
    line + usize::from(at == text.len() && !text.ends_with('\n'))
}

struct Search {
    regex: Regex,
    /// The same with a `^` that does not stand at the end of the text; see `translated_with_lines`.
    strict: Option<Regex>,
    /// The same with a word boundary that knows only ASCII letters, where the others know every letter.
    ascii: Option<Regex>,
    reads_line_ends: bool,
}

const LINE_START: &str = "(?m:^)";

impl Search {
    fn of(pattern: &str) -> Option<Search> {
        let java = translated_with_lines(pattern)?;
        let rust = java.replace(BOUNDARY, "\\b");
        let looks_around = ["(?=", "(?!", "(?<"].iter().any(|look| rust.contains(look));
        let strict = rust.replace(LINE_START, "(?m:^)(?!\\z)");
        let first = if looks_around { &strict } else { &rust };
        let compiled = |rust: &str| Regex::new(rust).ok();
        let ascii = match java == rust {
            true => None,
            false => Some(compiled(&java.replace(LINE_START, "(?m:^)(?!\\z)"))?),
        };
        let strict = match strict == *first {
            true => None,
            false => Some(compiled(&strict)?),
        };
        Some(Search {
            regex: compiled(first)?,
            strict,
            ascii,
            reads_line_ends: rust.contains("(?m:"),
        })
    }

    /// Every match in order, or `None` when Java may find others.
    fn matches(&self, text: &str) -> Option<Vec<Range>> {
        if self.reads_line_ends && text.contains(OTHER_LINE_ENDS) {
            return None;
        }
        let mut found = matches(&self.regex, text)?;
        let is_at_end = |found: &Range| found.end == text.len();
        if let Some(strict) = self.strict.as_ref().filter(|_| found.last().is_some_and(is_at_end)) {
            found = matches(strict, text)?;
        }
        match self.ascii.as_ref().filter(|_| !text.is_ascii()) {
            Some(ascii) if matches(ascii, text)? != found => None,
            _ => Some(found),
        }
    }
}

/// The matches as `Matcher.find` gives them: after an empty one the search goes on one character later.
fn matches(regex: &Regex, text: &str) -> Option<Vec<Range>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at <= text.len() {
        let Some(next) = regex.find_from_pos(text, at).ok()? else {
            break;
        };
        at = match text[next.end()..].chars().next() {
            Some(skipped) if next.start() == next.end() => next.end() + skipped.len_utf8(),
            None if next.start() == next.end() => text.len() + 1,
            _ => next.end(),
        };
        found.push(next.range());
    }
    Some(found)
}
