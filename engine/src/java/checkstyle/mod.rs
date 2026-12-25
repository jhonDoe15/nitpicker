mod coding;
mod comments;
pub mod javadoc;
mod jdoc;
mod legacy;
mod naming;
mod position;
mod report;
mod tokens;

use super::serial_fixtures;
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use report::Report;

/// The checks of the Checkstyle configuration a Java run writes. A file the engine cannot read the way Checkstyle
/// does gets one finding of rule `CheckstyleUnparsed` instead, so the caller hands that file to Checkstyle.
pub struct Checkstyle;

pub const UNPARSED: &str = "CheckstyleUnparsed";

impl FileRule for Checkstyle {
    fn id(&self) -> &'static str {
        "Checkstyle"
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if file.path.ends_with("module-info.java") {
            return;
        }
        let mut report = Report::new(file);
        if file.tree.root_node().has_error() || !run(file, &mut report) {
            report.findings.clear();
            report.push(1, 0, UNPARSED, String::new());
        }
        let ranges = serial_fixtures::type_ranges(file);
        report.findings.retain(|finding| {
            !(finding.rule.starts_with(naming::NAMING) && serial_fixtures::covered(&ranges, finding.line))
        });
        report.findings.sort();
        report.findings.dedup();
        out.append(&mut report.findings);
    }
}

fn run(file: &SourceFile, report: &mut Report) -> bool {
    legacy::check(file, report);
    naming::check(file, report);
    coding::check(file, report);
    tokens::check(file, report);
    let root = file.tree.root_node();
    for comment in javadoc_comments(&file.text) {
        // Checkstyle parses only a comment that sits on a declaration, so a misplaced one never reports a parse error.
        let Some(declaration) = position::documented(&file.text, root, &comment) else {
            let text = "Javadoc comment is placed in the wrong location.".to_string();
            report.at(
                comment.line,
                Some(comment.col),
                &jdoc::source("InvalidJavadocPosition"),
                text,
            );
            continue;
        };
        let parsed = javadoc::parse(&comment.body, comment.line, comment.col + 3);
        let empty = javadoc::JNode::branch("JAVADOC_CONTENT", Vec::new());
        let doc = jdoc::Doc {
            file,
            comment: &comment,
            root: parsed.as_ref().map_or(&empty, |parsed| &parsed.root),
            declaration,
        };
        match &parsed {
            Ok(_) => jdoc::check(&doc, report),
            Err(error) => {
                if !jdoc::check_unparsed(&doc, error, report) {
                    return false;
                }
            }
        }
    }
    true
}

pub use comments::javadoc_comments;
