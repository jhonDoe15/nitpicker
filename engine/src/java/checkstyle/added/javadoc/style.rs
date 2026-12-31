use super::html::{Finding, Html};
use super::scope::{self, Scopes};
use super::{Comments, Doc, Unclear, is_space};
use crate::engine::source::SourceFile;
use crate::java::checkstyle::added::module::{Message, Module, Unread, compiled};
use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;
use fancy_regex::Regex;

const NO_PERIOD: Message = Message::new("javadoc.noPeriod", "First sentence should end with a period.");
const EMPTY: Message = Message::new("javadoc.empty", "Javadoc has empty description section.");
const SENTENCE_END: &str = "([.?!][ \t\n\r\u{c}<])|([.?!]$)";
const CHECKED: [&str; 12] = [
    "ANNOTATION_DEF",
    "ANNOTATION_FIELD_DEF",
    "CLASS_DEF",
    "COMPACT_CTOR_DEF",
    "CTOR_DEF",
    "ENUM_CONSTANT_DEF",
    "ENUM_DEF",
    "INTERFACE_DEF",
    "METHOD_DEF",
    PACKAGE,
    "RECORD_DEF",
    "VARIABLE_DEF",
];
const PACKAGE: &str = "PACKAGE_DEF";

/// JavadocStyle: the end of the first sentence, an empty description, and HTML tags left open.
pub struct Style {
    module: Module,
    scopes: Scopes,
    sentence_end: Regex,
}

impl Style {
    pub fn of(module: Module) -> Result<Style, Unread> {
        Ok(Style {
            scopes: Scopes::of(&module)?,
            sentence_end: compiled(module.text("endOfSentenceFormat").unwrap_or(SENTENCE_END))?,
            module,
        })
    }

    pub fn find(&self, file: &SourceFile, layout: &Layout, report: &mut Report) -> bool {
        let tree = layout.tree;
        let Some(comments) = Comments::of(tree.text) else {
            return false;
        };
        let is_package_file = file.path.ends_with("package-info.java");
        let mut checked = tree.ids().filter(|id| {
            let kind = tree.kind(*id);
            CHECKED.contains(&kind)
                && self.module.visits(kind)
                && match kind {
                    PACKAGE => is_package_file,
                    _ => !scope::is_in_code(layout, *id) && self.scopes.hold(layout, *id),
                }
        });
        checked.all(|id| match comments.before(layout, id) {
            Ok(Some(doc)) => {
                self.check(layout, id, doc, report);
                true
            }
            Ok(None) => true,
            Err(Unclear) => false,
        })
    }

    fn check(&self, layout: &Layout, id: Id, doc: Doc, report: &mut Report) {
        let source = self.module.source("javadoc");
        let text = description(doc);
        let is_ended = || self.sentence_end.is_match(&text).unwrap_or(true) || returns_inline(&text);
        if text.is_empty() {
            if self.module.is_on("checkEmptyJavadoc", false) {
                report.at(doc.line, None, &source, self.module.message(EMPTY, &[]));
            }
        } else if self.module.is_on("checkFirstSentence", true)
            && !is_ended()
            && !(inherits(&text) && can_inherit(layout, id))
        {
            report.at(doc.line, None, &source, self.module.message(NO_PERIOD, &[]));
        }
        if self.module.is_on("checkHtml", true) {
            for Finding {
                line,
                column,
                message,
                text,
            } in Html::of(doc, &type_parameters(layout, id)).findings
            {
                report.at(line, column, &source, self.module.message(message, &[text]));
            }
        }
    }
}

/// The text before the first block tag: blank lines, and blanks and asterisks around each line, left out.
fn description(doc: Doc) -> String {
    let mut parts = Vec::new();
    for (_, line) in doc.lines() {
        let line = line.trim();
        let line = match line.strip_suffix("*/") {
            Some(before) => before.trim_end_matches('*').trim_end(),
            None => line,
        };
        let line = if parts.is_empty() {
            line.strip_prefix('/').unwrap_or(line)
        } else {
            line
        };
        let line = line.trim_start_matches(|c: char| c == '*' || c.is_whitespace());
        if line.starts_with('@') {
            break;
        }
        parts.push(line);
    }
    parts.retain(|part| !part.is_empty());
    parts.join("\n")
}

/// Whether a line holds `{@return ...}` before the first period with a blank after it. The Javadoc tool ends that
/// text itself.
fn returns_inline(text: &str) -> bool {
    let mut periods = text.match_indices('.').map(|(at, period)| at + period.len());
    let first = periods
        .find(|end| text[*end..].starts_with(is_space))
        .unwrap_or(text.len());
    text[..first].lines().any(|line| {
        line.split_once("{@return")
            .is_some_and(|(_, after)| after.contains('}'))
    })
}

fn inherits(text: &str) -> bool {
    text.starts_with("{@inheritDoc}")
}

fn can_inherit(layout: &Layout, id: Id) -> bool {
    let is_kept = |modifier| layout.has_modifier(id, modifier);
    layout.tree.kind(id) == "METHOD_DEF" && !is_kept("LITERAL_STATIC") && !is_kept("LITERAL_PRIVATE")
}

fn type_parameters<'f>(layout: &Layout<'_, 'f>, id: Id) -> Vec<&'f str> {
    super::types::names_in(layout, id, "TYPE_PARAMETERS", "TYPE_PARAMETER")
}
