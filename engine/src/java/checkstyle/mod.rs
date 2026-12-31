mod added;
mod coding;
mod comments;
mod indentation;
pub mod javadoc;
mod jdoc;
pub mod layout;
mod legacy;
mod naming;
mod position;
mod report;
mod tokens;
mod tree;

use super::serial_fixtures;
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use report::Report;

/// The checks of the Checkstyle configuration a Java run writes. A file the engine cannot read the way Checkstyle
/// does gets one finding of rule `CheckstyleUnparsed` instead, so the caller hands that file to Checkstyle.
pub struct Checkstyle;

pub const UNPARSED: &str = "CheckstyleUnparsed";

/// The checks a project without a formatter runs besides, with the Indentation of the given width when it has one.
pub struct CheckstyleLayout(pub Option<layout::Width>);

impl FileRule for CheckstyleLayout {
    fn id(&self) -> &'static str {
        self.0.map_or("CheckstyleLayout", |width| width.rule())
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        out.append(&mut answered(file, |report| layout::check(file, self.0, report)));
    }
}

/// The checks projects add to the configuration most often.
pub struct CheckstyleAdded;

impl FileRule for CheckstyleAdded {
    fn id(&self) -> &'static str {
        "CheckstyleAdded"
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        out.append(&mut answered(file, |report| added::check(file, report)));
    }
}

impl FileRule for Checkstyle {
    fn id(&self) -> &'static str {
        "Checkstyle"
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let mut findings = answered(file, |report| run(file, report));
        let ranges = serial_fixtures::type_ranges(file);
        findings.retain(|finding| {
            !(finding.rule.starts_with(naming::NAMING) && serial_fixtures::covered(&ranges, finding.line))
        });
        out.append(&mut findings);
    }
}

/// The findings of a file in order, or one that hands the file back when a check cannot read it as Checkstyle does.
fn answered(file: &SourceFile, check: impl FnOnce(&mut Report) -> bool) -> Vec<Finding> {
    if file.path.ends_with("module-info.java") {
        return Vec::new();
    }
    let mut report = Report::new(file);
    if file.tree.root_node().has_error() || !check(&mut report) {
        report.findings.clear();
        report.push(1, 0, UNPARSED, String::new());
    }
    report.findings.sort();
    report.findings.dedup();
    report.findings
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
