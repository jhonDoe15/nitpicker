//! prefer-predefined-assertion: a lookaround of one class that `\b`, `\B`, `^` or `$` says.
use crate::typescript::rules::regexp::analysis::first::follow::assertion_backward;
use crate::typescript::rules::regexp::ast::{Id, Kind, Look, SetKind};
use crate::typescript::rules::regexp::run::Run;

const RULE: &str = "regexp/prefer-predefined-assertion";

/// The lookaround's only element when it is a class or set.
fn characters(run: &Run, id: Id) -> Option<Id> {
    let pattern = run.pattern;
    let [alternative] = pattern.children(id) else {
        return None;
    };
    let [first] = pattern.children(*alternative) else {
        return None;
    };
    matches!(
        pattern.node(*first).kind,
        Kind::CharacterSet(_) | Kind::CharacterClass | Kind::ExpressionCharacterClass
    )
    .then_some(*first)
}

pub fn check(run: &mut Run, id: Id, look: Look) {
    if !run.wants(RULE) || !matches!(look, Look::Lookahead | Look::Lookbehind) {
        return;
    }
    let Some(chars) = characters(run, id) else { return };
    let node = run.pattern.node(chars).clone();
    match node.kind {
        Kind::CharacterSet(SetKind::Word) => return word(run, id, look, node.negate),
        Kind::CharacterSet(SetKind::Any) => return edge(run, id, look, !run.flags.dot_all),
        _ => {}
    }
    let set = run.analysis.set(chars);
    if !set.words.is_empty() {
        return;
    }
    let env = run.analysis.env;
    if set.chars.is_all() {
        edge(run, id, look, false);
    } else if set.chars == env.word {
        word(run, id, look, false);
    } else if set.chars == env.word.negate() {
        word(run, id, look, true);
    }
}

fn report(run: &mut Run, id: Id, kind: &str, replacement: &str) {
    run.report_node(
        RULE,
        id,
        format!("This lookaround assertion can be replaced with {kind} ('{replacement}')."),
    );
}

fn word(run: &mut Run, id: Id, look: Look, word_negated: bool) {
    let backward = assertion_backward(look);
    let mut negated = run.pattern.node(id).negate;
    if word_negated {
        if run.analysis.first_char_after(id, backward).edge {
            return;
        }
        negated = !negated;
    }
    let before = run.analysis.first_char_after(id, !backward);
    if before.edge {
        return;
    }
    let env = run.analysis.env;
    let other = if before.char.is_subset_of(&env.word) {
        false
    } else if before.char.is_subset_of(&env.word.negate()) {
        true
    } else {
        return;
    };
    if negated == other {
        report(run, id, "a negated word boundary assertion", "\\B");
    } else {
        report(run, id, "a word boundary assertion", "\\b");
    }
}

fn edge(run: &mut Run, id: Id, look: Look, line: bool) {
    if run.pattern.node(id).negate && run.flags.multiline == line {
        report(
            run,
            id,
            "an edge assertion",
            if look == Look::Lookahead { "$" } else { "^" },
        );
    }
}
