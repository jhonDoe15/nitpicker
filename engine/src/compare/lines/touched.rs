//! What the change touched, and whether a finding is on it.
use super::LineMap;
use crate::compare::keys::normalize;
use crate::compare::request::{Changed, Finding, LineSpan, Touched};
use crate::project::exceptions::sentence;
use std::collections::{HashMap, HashSet};

const EDITED_LINE_SENTENCE: &str = "New because this change edits the line: lines you change are held to the rule even \
                                    where the base already broke it. Leave the line as it was, or bring it up to the \
                                    rule.";

pub struct Touch<'r> {
    pub files: HashMap<&'r str, &'r Changed>,
    strict: HashSet<usize>,
    meet: HashSet<usize>,
    texts: HashMap<(bool, &'r str, i64, i64), &'r str>,
}

fn covers(ranges: &[(i64, i64)], line: i64) -> bool {
    ranges.iter().any(|&(start, end)| start <= line && line <= end)
}

impl<'r> Touch<'r> {
    pub fn of(touched: &'r Touched) -> Touch<'r> {
        Touch {
            files: touched.files.iter().map(|(path, changed)| (path.as_str(), changed)).collect(),
            strict: touched.strict.iter().copied().collect(),
            meet: touched.meet.iter().copied().collect(),
            texts: (touched.texts.iter())
                .map(|(head, path, line, from, text)| ((*head, path.as_str(), *line, *from), text.as_str()))
                .collect(),
        }
    }

    pub fn file(&self, path: &str) -> Option<&'r Changed> {
        self.files.get(path).copied()
    }

    pub fn is_held(&self, head: usize, finding: &Finding) -> bool {
        self.is_in_touched_code(head, finding) || self.is_on_added_line(finding)
    }

    fn is_in_touched_code(&self, head: usize, finding: &Finding) -> bool {
        if finding.classification != "enforceable" || !self.strict.contains(&head) {
            return false;
        }
        let Some(changed) = self.file(&finding.path) else { return false };
        let applies = finding.ratchet.as_ref().is_none_or(|ratchet| !ratchet.existing_code_only)
            || self.meet.contains(&head);
        changed.added || (applies && Self::is_on_edited_lines(finding, changed))
    }

    fn is_on_edited_lines(finding: &Finding, changed: &Changed) -> bool {
        let Some(line) = finding.line() else { return false };
        let end = finding.location.as_ref().and_then(|location| location.end_line).unwrap_or(line);
        changed.ranges.iter().any(|&(start, stop)| start <= end && line <= stop)
    }

    fn is_on_added_line(&self, finding: &Finding) -> bool {
        let existing_only = finding.ratchet.as_ref().is_some_and(|ratchet| ratchet.existing_code_only);
        existing_only
            && finding.line().is_some_and(|line| {
                self.file(&finding.path).is_some_and(|changed| covers(&changed.inserted, line))
            })
    }

    pub fn is_on_inserted_line(&self, finding: &Finding) -> bool {
        finding.line().is_some_and(|line| {
            self.file(&finding.path)
                .is_some_and(|changed| changed.added || covers(&changed.inserted, line))
        })
    }

    pub fn is_on_lone_inserted_line(&self, finding: &Finding) -> bool {
        finding.line().is_some_and(|line| {
            self.file(&finding.path)
                .is_some_and(|changed| !changed.added && changed.inserted.contains(&(line, line)))
        })
    }

    pub fn is_below_change(&self, finding: &Finding) -> bool {
        finding.line().is_some_and(|line| {
            self.file(&finding.path)
                .is_some_and(|changed| changed.ranges.iter().any(|&(start, _)| start < line))
        })
    }

    pub fn is_on_unchanged_line(&self, finding: &Finding) -> bool {
        finding.line().is_some_and(|line| {
            self.file(&finding.path)
                .is_none_or(|changed| !(changed.added || covers(&changed.ranges, line)))
        })
    }

    pub fn changed_by_diff(&self, finding: &Finding) -> bool {
        let Some(changed) = self.file(&finding.path) else { return false };
        let Some(line) = finding.line() else { return changed.added };
        let end = finding.location.as_ref().and_then(|location| location.end_line).unwrap_or(line);
        changed.added
            || changed.ranges.iter().any(|&(start, stop)| start <= end && line <= stop)
            || changed.deletions.iter().any(|&after| line <= after && after < end)
    }

    /// The message saying a finding is new because its line was edited, where it was.
    pub fn edited_message(&self, finding: &Finding, message: &str) -> Option<String> {
        let changed = self.file(&finding.path)?;
        let line = finding.line()?;
        let end = finding.location.as_ref().and_then(|location| location.end_line).unwrap_or(line).max(line);
        let edited = !changed.added
            && (line..=end).any(|at| covers(&changed.ranges, at) && !covers(&changed.inserted, at));
        edited.then(|| sentence::insert_before(message, EDITED_LINE_SENTENCE))
    }

    pub fn keeps_base_spans(&self, head: &Finding, base: &Finding, renames: &HashMap<String, String>) -> bool {
        let Some(spans) = head.ratchet.as_ref().and_then(|r| r.must_keep_unchanged_lines.as_ref()) else {
            return true;
        };
        let base_spans = base.ratchet.as_ref().and_then(|r| r.must_keep_unchanged_lines.as_ref());
        spans.iter().all(|span| {
            let base_span = base_spans.and_then(|all| span_for(span, all, renames));
            if base_spans.is_some() && base_span.is_none() {
                return false;
            }
            let kept = kept_lines(span, base_span, self.file(&span.path));
            kept as i64 * 2 > span.end_line - span.start_line + 1
        })
    }

    pub fn same_text(&self, path: &str, head: (i64, i64), base: (i64, i64)) -> bool {
        let head = self.texts.get(&(true, path, head.0, head.1));
        head.is_some() && head == self.texts.get(&(false, path, base.0, base.1))
    }
}

fn span_for<'s>(head: &LineSpan, base: &'s [LineSpan], renames: &HashMap<String, String>) -> Option<&'s LineSpan> {
    let wanted = normalize(&head.path);
    base.iter().find(|span| {
        let path = normalize(&span.path);
        renames.get(path.as_ref()).map_or(path.as_ref(), String::as_str) == wanted.as_ref()
    })
}

fn kept_lines(head: &LineSpan, base: Option<&LineSpan>, changed: Option<&Changed>) -> usize {
    let is_changed = |line: i64| changed.is_some_and(|file| file.added || covers(&file.ranges, line));
    let maps = changed.is_none_or(|file| !file.added && file.hunks.is_some());
    let lines = head.start_line..=head.end_line;
    match base.filter(|_| maps) {
        None => lines.filter(|line| !is_changed(*line)).count(),
        Some(base) => {
            let map = LineMap::of(changed);
            lines
                .filter(|&line| {
                    !is_changed(line)
                        && map
                            .base_line_of(line)
                            .is_some_and(|at| at >= base.start_line && at <= base.end_line)
                })
                .count()
        }
    }
}
