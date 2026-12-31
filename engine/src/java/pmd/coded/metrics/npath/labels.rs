//! Where `break` and `continue` go while the body of a statement is counted.
use super::Paths;
use super::points::{Point, State, Targets};

/// How the body of a statement can be left without a label.
#[derive(Clone, Copy, PartialEq)]
pub enum Leaves {
    Never,
    ByBreak,
    ByBreakOrContinue,
}

/// The targets a statement hides while its body is counted, and the ones it adds.
pub struct Labelled {
    breaks: Targets,
    continues: Targets,
    break_point: Point,
    pub continue_point: Point,
}

impl Paths<'_, '_, '_, '_> {
    /// Gives a statement its own targets for `break` and `continue`: under its labels, and without one where it can
    /// be left that way.
    pub fn enter(&mut self, node: u32, state: &mut State, leaves: Leaves) -> Labelled {
        let ctx = self.ctx;
        let labelled = Labelled {
            breaks: state.breaks.clone(),
            continues: state.continues.clone(),
            break_point: self.points.new(0),
            continue_point: self.points.new(0),
        };
        let labels = ctx.ancestors(node).take_while(|at| ctx.is(*at, "LabeledStatement"));
        let labels: Vec<String> = labels.map(|at| ctx.text(at, "Label")).collect();
        if leaves != Leaves::Never {
            state.breaks.nearest = Some(labelled.break_point);
        }
        if leaves == Leaves::ByBreakOrContinue {
            state.continues.nearest = Some(labelled.continue_point);
            state.continues.add(&labels, labelled.continue_point);
        }
        state.breaks.add(&labels, labelled.break_point);
        labelled
    }

    /// Puts the hidden targets back and lets the paths that broke out of the statement go on after it.
    pub fn exit(&mut self, labelled: Labelled, mut end: State) -> State {
        end.breaks = labelled.breaks;
        end.continues = labelled.continues;
        self.points.connect(labelled.break_point, end.current);
        end
    }
}
