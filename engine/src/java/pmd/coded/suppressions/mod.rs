//! PMD's UnnecessaryWarningSuppression (pmd-core `UnnecessaryPmdSuppressionRule`): the `@SuppressWarnings` values
//! and `// NOPMD` comments that silenced no finding of any rule of the run. It runs after every other rule of a file.
pub(crate) mod unused;

use crate::engine::finding::Finding;
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::pmd::suppress::{Suppressions, pmd_name, warning};

pub const CLASS: &str = "net.sourceforge.pmd.lang.rule.impl.UnnecessaryPmdSuppressionRule";

/// The port named for the rule: it reports nothing by itself, the rule list runs `unnecessary` last.
pub fn placeholder(_: &Ctx, _: &mut Vec<super::ctx::Hit>) {}

/// Where PMD reports one unused suppressor: a node, or the byte of a comment.
pub enum Place {
    Node(u32),
    Comment(usize),
}

pub fn unnecessary(ctx: &Ctx, quiet: &Suppressions) -> Vec<(Place, String)> {
    let annotations = if quiet.annotated() { ctx.all("Annotation") } else { &[] };
    let mut found: Vec<(Place, String)> = annotations
        .iter()
        .flat_map(|annotation| unused_in(ctx, quiet, *annotation))
        .collect();
    for byte in quiet.unused_comments() {
        found.push((Place::Comment(byte), "Unnecessary PMD suppression comment".to_string()));
    }
    found
}

/// What an annotation names that silenced nothing: the whole annotation when that is all of it.
fn unused_in(ctx: &Ctx, quiet: &Suppressions, annotation: u32) -> Vec<(Place, String)> {
    let Some(mut warning) = warning(ctx.machine, annotation) else {
        return Vec::new();
    };
    let written = warning.parts.len();
    warning.parts.retain(|(part, value)| {
        !quiet.part_used(*part) && (pmd_name(value) || (value == "unused" && unused::unambiguous(ctx, annotation)))
    });
    if written > 0 && warning.parts.len() == written {
        let message = "Unnecessary @SuppressWarnings annotation".to_string();
        return vec![(Place::Node(annotation), message)];
    }
    let shown = |value: &str| format!("Unnecessary suppression \"{value}\" in @SuppressWarnings annotation");
    let parts = warning.parts.iter();
    parts.map(|(part, value)| (Place::Node(*part), shown(value))).collect()
}

/// Adds the findings of the rule for a file; PMD does not let any suppressor silence them.
pub fn report(ctx: &Ctx, quiet: &Suppressions, rule: &str, out: &mut Vec<Finding>) -> usize {
    let found = unnecessary(ctx, quiet);
    let count = found.len();
    for (place, reason) in found {
        let (line, column) = match place {
            Place::Node(node) => (
                ctx.whole(node, "BeginLine").unwrap_or(0) as usize,
                ctx.whole(node, "BeginColumn").unwrap_or(0) as usize,
            ),
            Place::Comment(byte) => ctx.tree.place(ctx.file, byte),
        };
        let message = super::formatted(&reason, &[]);
        out.push(Finding {
            line,
            column,
            ..Finding::of_file(&ctx.file.path, rule.to_string(), message)
        });
    }
    count
}
