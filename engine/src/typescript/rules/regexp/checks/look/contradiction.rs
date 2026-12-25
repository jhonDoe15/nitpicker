//! no-contradiction-with-assertion: an alternative or optional quantifier right after an assertion whose characters
//! the assertion never accepts.
use crate::typescript::rules::regexp::analysis::first::follow::assertion_backward;
use crate::typescript::rules::regexp::analysis::first::{FirstConsumed, FirstLook};
use crate::typescript::rules::regexp::analysis::{are_potentially_empty, is_zero_length};
use crate::typescript::rules::regexp::ast::{Id, Kind, Look};
use crate::typescript::rules::regexp::checks::quantifiers::{Quant, quant_text};
use crate::typescript::rules::regexp::run::Run;

const RULE: &str = "regexp/no-contradiction-with-assertion";

pub fn check(run: &mut Run, id: Id, look: Look) {
    if !run.wants(RULE) {
        return;
    }
    analyse(run, id, look, false);
    analyse(run, id, look, true);
}

/// `isTrivialAssertion`.
fn is_trivial(run: &Run, id: Id, look: Look, backward: bool) -> bool {
    if look != Look::Word && assertion_backward(look) != backward {
        return true;
    }
    if matches!(look, Look::Lookahead | Look::Lookbehind)
        && are_potentially_empty(run.pattern, run.pattern.children(id), run.flags)
    {
        return true;
    }
    let looked = run.analysis.first_consumed(id, backward).to_look();
    if looked.char.is_empty() || looked.char.is_all() {
        return true;
    }
    let after = run.analysis.first_char_after(id, backward);
    !after.edge
        && ((looked.exact && looked.char.is_superset_of(&after.char)) || looked.char.is_disjoint_with(&after.char))
}

fn disjoint(one: &FirstLook, other: &FirstLook) -> bool {
    !(one.edge && other.edge) && one.char.is_disjoint_with(&other.char)
}

struct Search<'l> {
    assertion: Id,
    look: &'l FirstLook,
    backward: bool,
}

fn analyse(run: &mut Run, id: Id, look: Look, backward: bool) {
    if is_trivial(run, id, look, backward) {
        return;
    }
    let looked = run.analysis.first_consumed(id, backward).to_look();
    let search = Search {
        assertion: id,
        look: &looked,
        backward,
    };
    let pattern = run.pattern;
    let mut element = id;
    loop {
        let Some(parent) = pattern.parent(element) else { return };
        let held = pattern.node(parent);
        match held.kind {
            Kind::Quantifier if held.max == 1.0 => {
                element = parent;
                continue;
            }
            Kind::Alternative => {}
            _ => return,
        }
        let elements = pattern.children(parent);
        let index = elements.iter().position(|at| *at == element).unwrap_or(0);
        let following: Vec<Id> = if backward {
            elements[..index].iter().rev().copied().collect()
        } else {
            elements[index + 1..].to_vec()
        };
        for next in following {
            if search.within(run, next) || !is_zero_length(pattern, next, run.flags) {
                return;
            }
        }
        let Some(holder) = pattern.parent(parent) else { return };
        let outer = pattern.node(holder);
        let passes = match outer.kind {
            Kind::Group | Kind::CapturingGroup => true,
            Kind::Assertion(kind) => assertion_backward(kind) != backward,
            _ => false,
        };
        if !(passes && outer.children.len() == 1) {
            return;
        }
        element = holder;
    }
}

impl Search<'_> {
    /// `tryFindContradictionIn`.
    fn within(&self, run: &mut Run, id: Id) -> bool {
        if self.contradicts(run, id) {
            return true;
        }
        let node = run.pattern.node(id).clone();
        match node.kind {
            Kind::CapturingGroup | Kind::Group => {
                let mut some = false;
                for alternative in &node.children {
                    some |= self.within_alternative(run, *alternative);
                }
                some
            }
            Kind::Quantifier if node.max == 1.0 => self.within(run, node.children[0]),
            Kind::Assertion(look @ (Look::Lookahead | Look::Lookbehind))
                if assertion_backward(look) == self.backward =>
            {
                for alternative in &node.children {
                    self.within_alternative(run, *alternative);
                }
                false
            }
            _ => false,
        }
    }

    /// `tryFindContradictionInAlternative`; matching backward it starts past the last element, as the plugin does,
    /// and so looks at no element.
    fn within_alternative(&self, run: &mut Run, id: Id) -> bool {
        if self.contradicts(run, id) {
            return true;
        }
        if self.backward {
            return false;
        }
        for element in run.pattern.children(id).to_vec() {
            if self.within(run, element) {
                return true;
            }
            if !is_zero_length(run.pattern, element, run.flags) {
                break;
            }
        }
        false
    }

    fn contradicts(&self, run: &mut Run, id: Id) -> bool {
        match run.pattern.node(id).kind {
            Kind::Alternative => self.alternative(run, id),
            Kind::Quantifier => self.quantifier(run, id),
            _ => false,
        }
    }

    fn alternative(&self, run: &mut Run, id: Id) -> bool {
        let mut consumed = (*run.analysis.first_consumed(id, self.backward)).clone();
        if consumed.empty() {
            let after = run.analysis.first_consumed_after(id, self.backward);
            let mut items = [consumed, after].into_iter();
            consumed = FirstConsumed::concat(|| items.next(), run.analysis.env.max);
        }
        if !disjoint(self.look, &consumed.to_look()) {
            return false;
        }
        let (assertion, alternative) = (run.mention(self.assertion), run.mention(id));
        let message = format!(
            "The alternative {alternative} can never be entered because it contradicts with the assertion \
            {assertion}. Either change the alternative or assertion to resolve the contradiction."
        );
        run.report_node(RULE, id, message);
        true
    }

    fn quantifier(&self, run: &mut Run, id: Id) -> bool {
        let node = run.pattern.node(id).clone();
        if node.max == 0.0 || node.min != 0.0 {
            return false;
        }
        let consumed = run.analysis.first_consumed(node.children[0], self.backward);
        if disjoint(self.look, &consumed.to_look()) {
            let (assertion, quant) = (run.mention(self.assertion), run.mention(id));
            let message = format!(
                "The quantifier {quant} can never be entered because its element contradicts with the assertion \
                {assertion}. Change or remove the quantifier or change the assertion to resolve the contradiction."
            );
            run.report_node(RULE, id, message);
            return true;
        }
        if disjoint(self.look, &run.analysis.first_char_after(id, self.backward)) {
            let new_quant = quant_text(Quant {
                min: 1.0,
                max: node.max,
                greedy: Some(node.greedy),
            });
            let (assertion, quant) = (run.mention(self.assertion), run.mention(id));
            let message = format!(
                "The quantifier {quant} is always entered despite having a minimum of 0. This is because the \
                assertion {assertion} contradicts with the element(s) after the quantifier. Either set the minimum to \
                1 ({new_quant}) or change the assertion."
            );
            run.report_node(RULE, id, message);
            return true;
        }
        false
    }
}
