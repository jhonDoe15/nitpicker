//! What a variable of the file holds, remembered so that each is read once, and how far the reading may go.
use super::made::{Made, Sought};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// Methods that change the value they are called on.
const WRITING: [&str; 8] = ["set", "append", "delete", "push", "unshift", "add", "splice", "assign"];

/// How many expressions are read for one value before the rule gives up and stays silent.
const STEPS: u32 = 10_000;

/// How many variables are followed into one another, which also bounds the stack.
const DEPTH: usize = 64;

/// What was found for a variable, and where the earliest code that was read for it starts.
type Answer = (Made, u32);

pub struct Followed {
    /// The variables that are being read, outermost first.
    open: RefCell<Vec<SymbolId>>,
    known: RefCell<HashMap<SymbolId, Answer>>,
    /// The outermost open variable that a cycle led back to.
    cut: Cell<usize>,
    steps: Cell<u32>,
    given_up: Cell<bool>,
}

impl Default for Followed {
    fn default() -> Self {
        Followed {
            open: RefCell::default(),
            known: RefCell::default(),
            cut: Cell::new(usize::MAX),
            steps: Cell::new(0),
            given_up: Cell::new(false),
        }
    }
}

impl Followed {
    /// Counts one more expression, and says whether it may still be read.
    pub fn step(&self) -> bool {
        self.steps.set(self.steps.get().saturating_add(1));
        if self.steps.get() > STEPS {
            self.given_up.set(true);
        }
        !self.given_up.get()
    }

    /// The reading stopped early, so nothing can be said about the value.
    pub fn gave_up(&self) -> bool {
        self.given_up.get()
    }
}

impl<'b> Sought<'_, 'b> {
    /// An answer that a cycle cut short depends on where the reading started, so it is not remembered.
    pub fn variable(&self, symbol: SymbolId) -> Made {
        let followed = &self.followed;
        let open = followed.open.borrow().iter().position(|open| *open == symbol);
        if let Some(position) = open {
            followed.cut.set(followed.cut.get().min(position));
            return Made::No;
        }
        let known = followed.known.borrow().get(&symbol).copied();
        if let Some((made, from)) = known {
            self.from.set(self.from.get().min(from));
            return made;
        }
        let depth = followed.open.borrow().len();
        if depth >= DEPTH {
            followed.given_up.set(true);
            return Made::No;
        }
        let before = (followed.cut.replace(usize::MAX), self.from.replace(u32::MAX));
        followed.open.borrow_mut().push(symbol);
        let made = self.declared(symbol);
        followed.open.borrow_mut().pop();
        let (cut, from) = (followed.cut.get(), self.from.get());
        if cut >= depth {
            followed.known.borrow_mut().insert(symbol, (made, from));
        }
        followed
            .cut
            .set(before.0.min(if cut < depth { cut } else { usize::MAX }));
        self.from.set(before.1.min(from));
        made
    }

    /// From where it is declared and from what is done with it later.
    fn declared(&self, symbol: SymbolId) -> Made {
        let Some(declarator) = self.inputs.nodes.declarator(symbol) else {
            return Made::No;
        };
        if declarator.id.get_binding_identifier().is_none() {
            return Made::No;
        }
        self.from.set(self.from.get().min(declarator.span.start));
        let mut made = declarator.init.as_ref().map_or(Made::No, |init| self.of(init));
        let nodes = self.inputs.nodes;
        for used in nodes.uses(symbol) {
            let (above, parent) = nodes.above(used);
            match parent {
                AstKind::AssignmentExpression(assignment)
                    if assignment.left.span() == nodes.semantic.nodes().kind(used).span() =>
                {
                    made = made.max(self.of(&assignment.right));
                }
                AstKind::StaticMemberExpression(member) if made == Made::Copy => {
                    let written = match nodes.above(above).1 {
                        AstKind::CallExpression(_) => WRITING.contains(&member.property.name.as_str()),
                        AstKind::AssignmentExpression(assignment) => assignment.left.span() == member.span,
                        _ => false,
                    };
                    if written {
                        made = Made::Changed;
                    }
                }
                AstKind::ComputedMemberExpression(member) if made == Made::Copy => {
                    let target = nodes.above(above).1;
                    if matches!(target, AstKind::AssignmentExpression(to) if to.left.span() == member.span) {
                        made = Made::Changed;
                    }
                }
                _ => {}
            }
        }
        made
    }
}
