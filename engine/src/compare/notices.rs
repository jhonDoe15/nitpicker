//! What is added to the new findings once they are known: where a moved number came from, and what a report the base
//! did not have leaves uncompared.
use super::flow::{Context, Entry};
use super::keys::Moves;
use super::request::{Cause, Finding};
use crate::project::exceptions::sentence;
use std::collections::HashSet;

const LISTED_FILES: usize = 3;
const MOVED_BY: &str = "The change edited none of its files: it moved the numbers through ";
const MOVED_ELSEWHERE: &str = "The change edited none of its files or of the files around it now, so the numbers \
                               moved through dependencies it removed or files it added elsewhere.";
const BROKEN_ON_HEAD: (&str, &str) = ("The base produced this ", " report, so the change broke it.");
const NOT_COMPARED: (&str, &str) = ("Not enforced: no base ", " report shows whether the change added it.");
const WHOLE_PROJECT: &str = ".";

fn folder_of(file: &str) -> &str {
    file.rfind('/').map_or(".", |at| &file[..at])
}

fn changed_in<'f>(folders: &[String], changed: &[&'f str]) -> Vec<&'f str> {
    let inside: HashSet<&str> = folders.iter().map(String::as_str).collect();
    changed.iter().copied().filter(|file| inside.contains(folder_of(file))).collect()
}

fn cause_text(cause: &Cause, changed: &[&str]) -> String {
    let units: Vec<String> = (cause.units.iter())
        .filter_map(|unit| {
            let files = changed_in(&unit.folders, changed);
            let listed = files.iter().take(LISTED_FILES).copied().collect::<Vec<_>>().join(", ");
            let more = match files.len().checked_sub(LISTED_FILES) {
                Some(more) if more > 0 => format!(" and {more} more"),
                _ => String::new(),
            };
            (!files.is_empty()).then(|| format!("{} ({listed}{more})", unit.unit))
        })
        .collect();
    if units.is_empty() {
        MOVED_ELSEWHERE.to_string()
    } else {
        format!("{MOVED_BY}{}.", units.join(", "))
    }
}

pub fn untouched_causes(context: &Context, findings: &mut [Entry]) {
    let Some(touch) = &context.touch else { return };
    let mut changed: Vec<&str> = touch.files.keys().copied().collect();
    changed.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    for entry in findings {
        let Some(cause) = &context.head[entry.head].cause else { continue };
        if !changed_in(&cause.folders, &changed).is_empty() {
            continue;
        }
        let text = cause_text(cause, &changed);
        entry.message = if sentence::has_sentence(&entry.message) {
            sentence::insert_before(&entry.message, &text)
        } else {
            sentence::append(&entry.message, &text)
        };
        entry.modified = true;
    }
}

fn under(path: &str, directory: &str) -> bool {
    directory == WHOLE_PROJECT
        || path == directory
        || path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'))
}

struct Notice {
    tool: String,
    prefix: Option<String>,
    key: String,
    scope: Vec<String>,
}

fn scope_of(notice: &Finding) -> Vec<String> {
    notice.not_run_scope.clone().unwrap_or_else(|| vec![WHOLE_PROJECT.to_string()])
}

fn base_notice(notice: &Finding, moves: &Moves) -> Notice {
    let mut scope = scope_of(notice);
    if !scope.iter().any(|directory| directory == WHOLE_PROJECT) {
        let moved: Vec<String> = (scope.iter())
            .flat_map(|directory| {
                (moves.ordered.iter()).filter(|(from, _)| under(from, directory)).map(|(_, to)| to.clone())
            })
            .collect();
        scope.extend(moved);
    }
    Notice {
        tool: notice.tool.clone(),
        prefix: notice.not_run_identity_prefix.clone(),
        key: moves.key(notice),
        scope,
    }
}

fn in_scope(scope: &[&String], path: &str) -> bool {
    scope.iter().any(|directory| under(path, directory))
}

fn also_not_run(notices: &[Notice], head: &Finding) -> bool {
    let same: Vec<&Notice> = (notices.iter())
        .filter(|base| base.tool == head.tool && base.prefix == head.not_run_identity_prefix)
        .collect();
    let key = Moves::unmoved_key(head);
    let scope: Vec<&String> = same.iter().flat_map(|base| &base.scope).collect();
    same.iter().any(|base| base.key == key) || scope_of(head).iter().all(|directory| in_scope(&scope, directory))
}

fn covered(notices: &[Notice], finding: &Finding) -> bool {
    notices.iter().any(|base| {
        base.tool == finding.tool
            && finding.identity.starts_with(base.prefix.as_deref().unwrap_or(""))
            && in_scope(&base.scope.iter().collect::<Vec<_>>(), &finding.path)
    })
}

fn reclassify(entry: &mut Entry, tool: &str, classification: &'static str, (before, after): (&str, &str)) {
    entry.message = format!("{} {before}{tool}{after}", entry.message);
    entry.classification = Some(classification);
    entry.modified = true;
}

pub fn missing_reports(context: &Context, findings: &mut [Entry]) {
    let notices: Vec<Notice> = (context.base.iter())
        .filter(|finding| finding.tool_not_run)
        .map(|notice| base_notice(notice, &context.moves))
        .collect();
    for entry in findings {
        let finding = &context.head[entry.head];
        if finding.tool_not_run {
            if !also_not_run(&notices, finding) {
                reclassify(entry, &finding.tool, "tool-error", BROKEN_ON_HEAD);
            }
        } else if finding.classification == "enforceable" && covered(&notices, finding) {
            reclassify(entry, &finding.tool, "descriptive", NOT_COMPARED);
        }
    }
}
