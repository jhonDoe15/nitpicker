//! RedundantNullCheck (Error Prone 2.50.0): a `==` or `!=` null check of an expression that language semantics or
//! nullness annotations say is never null. `null_check_gate` works out, per check, what Error Prone reports; where it
//! is not modelled, or the file holds something that changes what the compiler sees (a unicode escape, a syntax
//! error), the file goes back to Error Prone.
//!
//! `Objects.requireNonNull` is flagged only with the check's `CheckRequireNonNull` option, which sends the check to
//! Error Prone, so it is not looked at here. The null check that Lombok's `@NonNull` writes into a method sits on the
//! annotation, generated code whose findings the engine never reports (see the README).
use super::may_report::has_word;
use super::null_check_gate::{Gate, Verdict, null_check};
use super::Context;
use crate::engine::source::walk;
use tree_sitter::Node;

const CHECK: &str = "RedundantNullCheck";
const MESSAGE: &str = "Null check on an expression that is statically determined to be non-null according to language semantics or nullness annotations.";

pub fn redundant_null_check(context: &Context, root: Node) {
    let file = context.file;
    // A unicode escape can spell `null`; without the word (or an escape) there is no null check to find.
    if file.text.contains("\\u") || (root.has_error() && has_word(&file.text, "null")) {
        context.hand_back(CHECK, root);
        return;
    }
    if !has_word(&file.text, "null") {
        return;
    }
    let gate = Gate::new(file, context.resolver.index, context.resolver.scope).with_sources(Some((&context.project.sources, context.project.run)));
    walk(root, |node| {
        let Some((offset, expression)) = null_check(file, node) else { return };
        match gate.verdict(expression) {
            Verdict::Row => context.report(CHECK, node, offset, MESSAGE),
            Verdict::Unsure => context.hand_back(CHECK, node),
            Verdict::NoRow => {}
        }
    });
}
