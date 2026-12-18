mod coding;
mod comments;
pub mod javadoc;
mod jdoc;
mod legacy;
mod naming;
mod position;
mod report;
mod tokens;

use crate::engine::{FileRule, Project};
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
        check_with(file, false, out);
    }
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        check_with(file, crate::java::test_only(project), out);
    }
}

fn check_with(file: &SourceFile, test_only: bool, out: &mut Vec<Finding>) {
    if file.path.ends_with("module-info.java") {
        return;
    }
    let mut report = Report::new(file);
    if file.tree.root_node().has_error() || !run(file, test_only, &mut report) {
        report.findings.clear();
        report.push(1, 0, UNPARSED, String::new());
    }
    report.findings.sort();
    report.findings.dedup();
    out.append(&mut report.findings);
}

fn run(file: &SourceFile, test_only: bool, report: &mut Report) -> bool {
    legacy::check(file, test_only, report);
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

pub fn dump(args: &[String]) {
    let mut arguments = crate::cli::Args::new("checkstyle-javadoc-trees", args);
    let (mut list, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let (list, out) = (arguments.required(list, "--files"), arguments.required(out, "--out"));
    let mut text = String::new();
    for path in crate::cli::args::lines(&list) {
        let path = path.as_str();
        let Some(source) = crate::engine::source::read_text(std::path::Path::new(path)) else {
            continue;
        };
        for comment in javadoc_comments(&source) {
            let parsed = javadoc::parse(&comment.body, comment.line, comment.col + 3);
            let status = if parsed.is_ok() { "-" } else { "error" };
            text.push_str(&format!(
                "@ {path}\t{}\t{}\t?\t{status}\t?\n",
                comment.line, comment.col
            ));
            if let Ok(parsed) = parsed {
                print(&parsed.root, 0, &mut text);
            }
        }
    }
    crate::cli::args::write(&out, &text);
}

fn print(node: &javadoc::JNode, depth: usize, out: &mut String) {
    let text = node
        .text
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    out.push_str(&format!(
        "{depth} {} {}:{} {text}\n",
        node.kind, node.line, node.col
    ));
    for child in &node.children {
        print(child, depth + 1, out);
    }
}
