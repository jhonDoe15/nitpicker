//! no-useless-assertions: an assertion that always accepts or always rejects, from the characters around it; once
//! the pattern is read, again for the ones not reported, with the zero-length elements before each moved after it.
use crate::typescript::rules::regexp::analysis::first::FirstLook;
use crate::typescript::rules::regexp::analysis::first::follow::assertion_backward;
use crate::typescript::rules::regexp::analysis::{are_potentially_empty, is_zero_length};
use crate::typescript::rules::regexp::ast::{Id, Kind, Look};
use crate::typescript::rules::regexp::run::Run;

const RULE: &str = "regexp/no-useless-assertions";

#[derive(Default)]
pub struct Useless {
    reported: Vec<Id>,
    all: Vec<Id>,
}

fn look_of(run: &Run, id: Id) -> Look {
    match run.pattern.node(id).kind {
        Kind::Assertion(look) => look,
        _ => Look::Start,
    }
}

fn contains_assertion(run: &Run, id: Id) -> bool {
    run.pattern
        .descendants(id)
        .any(|at| matches!(run.pattern.node(at).kind, Kind::Assertion(_)))
}

/// `isSingleCharacterAssertion`: the assertion looks at exactly one character in the direction.
fn single_character(run: &Run, id: Id, backward: bool) -> bool {
    let look = look_of(run, id);
    match look {
        Look::Word => return false,
        Look::Start => return backward,
        Look::End => return !backward,
        _ => {}
    }
    if assertion_backward(look) != backward {
        return false;
    }
    run.pattern.children(id).iter().all(|alternative| {
        if !contains_assertion(run, *alternative) {
            return run.analysis.length_range(*alternative) == (1.0, 1.0);
        }
        let (mut consumed, mut asserted) = (false, false);
        let mut elements = run.pattern.children(*alternative).to_vec();
        if backward {
            elements.reverse();
        }
        for element in elements {
            let is_assertion = matches!(run.pattern.node(element).kind, Kind::Assertion(_));
            if consumed {
                if is_assertion && single_character(run, element, !backward) {
                    continue;
                }
                return false;
            }
            if is_assertion && single_character(run, element, backward) {
                asserted = true;
                continue;
            }
            if contains_assertion(run, element) {
                return false;
            }
            match run.analysis.length_range(element) {
                (_, max) if max == 0.0 => {}
                (1.0, 1.0) => consumed = true,
                _ => return false,
            }
        }
        consumed || asserted
    })
}

impl Useless {
    pub fn enter(&mut self, run: &mut Run, id: Id) {
        if !run.wants(RULE) {
            return;
        }
        self.verify(run, id, false);
        self.all.push(id);
    }

    pub fn leave(&mut self, run: &mut Run) {
        for id in self.all.clone() {
            if !self.reported.contains(&id) {
                self.verify(run, id, true);
            }
        }
    }

    /// `getFirstCharAfter`, or with `reorder` what is after the assertion once the zero-length elements before it
    /// that hold no reported assertion are moved after it.
    fn after(&self, run: &Run, id: Id, backward: bool, reorder: bool) -> FirstLook {
        let analysis = &run.analysis;
        let mut result = analysis.first_char_after(id, backward);
        let pattern = run.pattern;
        let Some(parent) = pattern
            .parent(id)
            .filter(|parent| pattern.node(*parent).kind == Kind::Alternative)
        else {
            return result;
        };
        if !reorder {
            return result;
        }
        let elements = pattern.children(parent);
        let index = elements.iter().position(|at| *at == id).unwrap_or(0);
        let before: Vec<Id> = if backward {
            elements[index + 1..].to_vec()
        } else {
            elements[..index].iter().rev().copied().collect()
        };
        for other in before {
            if !is_zero_length(pattern, other, run.flags)
                || self
                    .reported
                    .iter()
                    .any(|reported| pattern.descendants(other).contains(reported))
            {
                break;
            }
            let looked = analysis.first_consumed(other, backward).to_look();
            let char = result.char.intersect(&looked.char);
            let exact = (result.exact && looked.exact) || char.is_empty();
            result = FirstLook {
                char,
                exact,
                edge: result.edge && looked.edge,
            };
        }
        result
    }

    fn report(&mut self, run: &mut Run, id: Id, message: impl FnOnce(&str) -> String) {
        self.reported.push(id);
        let assertion = run.mention(id);
        run.report_node(RULE, id, message(&assertion));
    }

    fn verify(&mut self, run: &mut Run, id: Id, reorder: bool) {
        match look_of(run, id) {
            look @ (Look::Start | Look::End) => self.edge(run, id, look, reorder),
            Look::Word => self.word(run, id, reorder),
            look => self.lookaround(run, id, look, reorder),
        }
    }

    fn edge(&mut self, run: &mut Run, id: Id, look: Look, reorder: bool) {
        let next = self.after(run, id, assertion_backward(look), reorder);
        let side = if look == Look::End { "followed" } else { "preceded" };
        let line = &run.analysis.env.line_terminator;
        let multiline = run.flags.multiline;
        let message: Option<String> = if next.edge {
            if !multiline {
                next.char
                    .is_empty()
                    .then(|| format!("will always accept because it is never {side} by a character."))
            } else if next.char.is_subset_of(line) {
                let end = if look == Look::End { "end" } else { "start" };
                Some(format!(
                    "will always accept because it is {side} by a line-terminator character or the {end} of the \
                    input string."
                ))
            } else {
                None
            }
        } else if !multiline {
            Some(format!("will always reject because it is {side} by a character."))
        } else if next.char.is_disjoint_with(line) {
            Some(format!(
                "will always reject because it is {side} by a non-line-terminator character."
            ))
        } else if next.char.is_subset_of(line) {
            Some(format!(
                "will always accept because it is {side} by a line-terminator character."
            ))
        } else {
            None
        };
        if let Some(message) = message {
            self.report(run, id, |assertion| format!("{assertion} {message}"));
        }
    }

    fn word(&mut self, run: &mut Run, id: Id, reorder: bool) {
        let word = run.analysis.env.word.clone();
        let next = self.after(run, id, false, reorder);
        let prev = self.after(run, id, true, reorder);
        let next_word = next.char.is_subset_of(&word) && !next.edge;
        let prev_word = prev.char.is_subset_of(&word) && !prev.edge;
        let next_non_word = next.char.is_disjoint_with(&word);
        let prev_non_word = prev.char.is_disjoint_with(&word);
        let negate = run.pattern.node(id).negate;
        let (accept, reject) = if negate {
            ("reject", "accept")
        } else {
            ("accept", "reject")
        };
        let mut say = |this: &mut Useless, result: &str, before: &str, after: &str| {
            this.report(run, id, |assertion| {
                format!(
                    "{assertion} will always {result} because it is preceded by a {before} character and \
                followed by a {after} character."
                )
            });
        };
        if prev_non_word {
            if next_word {
                say(self, accept, "non-word", "word");
            }
            if next_non_word {
                say(self, reject, "non-word", "non-word");
            }
        }
        if prev_word {
            if next_non_word {
                say(self, accept, "word", "non-word");
            }
            if next_word {
                say(self, reject, "word", "word");
            }
        }
    }

    fn lookaround(&mut self, run: &mut Run, id: Id, look: Look, reorder: bool) {
        if are_potentially_empty(run.pattern, run.pattern.children(id), run.flags) {
            return;
        }
        let backward = assertion_backward(look);
        let after = self.after(run, id, backward, reorder);
        let alternatives = run.pattern.children(id).to_vec();
        let first = run.analysis.first_consumed_of(&alternatives, backward).to_look();
        let negate = run.pattern.node(id).negate;
        let (accept, reject) = if negate {
            ("reject", "accept")
        } else {
            ("accept", "reject")
        };
        let kind = if look == Look::Lookahead {
            "lookahead"
        } else {
            "lookbehind"
        };
        let negative = if negate { "negative " } else { "" };
        if after.char.is_disjoint_with(&first.char) && !(after.edge && first.edge) {
            self.report(run, id, |assertion| {
                format!("The {negative}{kind} {assertion} will always {reject}.")
            });
        }
        let edge_subset = first.edge || !after.edge;
        if first.exact && edge_subset && after.char.is_subset_of(&first.char) && single_character(run, id, backward) {
            self.report(run, id, |assertion| {
                format!("The {negative}{kind} {assertion} will always {accept}.")
            });
        }
    }
}
