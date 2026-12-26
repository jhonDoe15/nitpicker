//! Constant folding of operator chains without recursion: a chain thousands of operators long is folded once, each
//! operator kept in a table, however deep the chain and however many of its levels are asked about.
use super::constant::TEXT_RANGE;
use super::constant::{Constant, infix};
use super::expr::unwrap;
use super::scope::Resolver;
use crate::java::fields::Fields;
use std::cell::RefCell;
use std::rc::Rc;
use tree_sitter::Node;

/// The folded value of each node of a chain, by node id.
pub type Folded<V> = RefCell<rustc_hash::FxHashMap<usize, Option<V>>>;

/// A string value: the text of a shared buffer between two offsets.
pub type Piece = (Rc<RefCell<String>>, usize, usize);

/// What is left to do for a chain of `+`: read an operand, or note the text of one whose operands are read, which
/// starts at that place of the buffer.
enum Step<'t> {
    Enter(Node<'t>),
    Leave(Node<'t>, Option<usize>),
}

/// The text of the operands read so far.
#[derive(Default)]
struct Joined {
    buffer: Option<Rc<RefCell<String>>>,
    /// Where the text starts in the buffer, when that is the text of an earlier chain.
    first: usize,
}

impl Joined {
    fn length(&self) -> Option<usize> {
        self.buffer.as_ref().map(|buffer| buffer.borrow().len())
    }

    /// Adds an operand, unless the text gets too long.
    fn add(&mut self, (piece, start, end): Piece) -> bool {
        if let Some(buffer) = &self.buffer {
            let text = piece.borrow()[start..end].to_string();
            if buffer.borrow().len() + text.len() > TEXT_RANGE {
                return false;
            }
            buffer.borrow_mut().push_str(&text);
        } else if piece.borrow().len() == end {
            self.first = start;
            self.buffer = Some(piece);
        } else {
            let text = piece.borrow()[start..end].to_string();
            self.buffer = Some(Rc::new(RefCell::new(text)));
        }
        true
    }
}

/// Folds `top` and the operators under it that `step` asks about, deepest first, with a stack instead of recursion.
/// `step` folds one node from the values of its operands; when an operand is a node of the chain not yet folded,
/// `step` hands it back, it is folded, and `step` runs again for the node. `inner` tells the nodes of the chain.
pub fn fold<'t, V: Clone>(
    top: Node<'t>,
    folded: &Folded<V>,
    inner: impl Fn(Node<'t>) -> bool,
    step: impl Fn(Node<'t>) -> Result<Option<V>, Node<'t>>,
) -> Option<V> {
    let mut stack = vec![top];
    while let Some(&node) = stack.last() {
        if folded.borrow().contains_key(&node.id()) {
            stack.pop();
            continue;
        }
        match step(node) {
            Ok(value) => {
                folded.borrow_mut().insert(node.id(), value);
                stack.pop();
            }
            Err(operand)
                if inner(operand) && !folded.borrow().contains_key(&operand.id()) && operand.id() != node.id() =>
            {
                stack.push(operand);
            }
            Err(_) => {
                folded.borrow_mut().insert(node.id(), None);
                stack.pop();
            }
        }
    }
    folded.borrow().get(&top.id()).cloned().flatten()
}

/// The value of `operand` when it is folded already or is not a node of the chain (then `outside` gives it), or
/// the node to fold first.
pub fn operand<'t, V: Clone>(
    operand: Node<'t>,
    folded: &Folded<V>,
    inner: impl Fn(Node<'t>) -> bool,
    outside: impl FnOnce(Node<'t>) -> Option<V>,
) -> Result<Option<V>, Node<'t>> {
    if !inner(operand) {
        return Ok(outside(operand));
    }
    match folded.borrow().get(&operand.id()) {
        Some(value) => Ok(value.clone()),
        None => Err(operand),
    }
}

fn binary(node: Node) -> bool {
    node.kind() == "binary_expression"
}

impl Resolver<'_> {
    pub(super) fn folded_number(&self, expression: Node) -> Option<Constant> {
        fold(expression, &self.numbers, binary, |node| {
            let value = |side: &'static str| match node.field(side) {
                Some(side) => operand(unwrap(side), &self.numbers, binary, |side| self.constant_number(side)),
                None => Ok(None),
            };
            let Some(operator) = node.field("operator") else {
                return Ok(None);
            };
            let operator = self.file.text_of(operator);
            let Some(right) = value("right")? else { return Ok(None) };
            let Some(left) = value("left")? else { return Ok(None) };
            Ok(match infix(operator, left, right) {
                Ok(Some(Constant::Bool(_)) | None) | Err(_) => None,
                Ok(Some(value)) => Some(value),
            })
        })
    }

    pub(super) fn folded_boolean<'t>(&self, expression: Node<'t>) -> Option<bool> {
        fold(expression, &self.booleans, binary, |node| {
            let Some(operator) = node.field("operator") else {
                return Ok(None);
            };
            let operator = self.file.text_of(operator);
            if !matches!(
                operator,
                "&&" | "&" | "||" | "|" | "^" | "!=" | "==" | "<" | "<=" | ">" | ">="
            ) {
                return Ok(None);
            }
            let (Some(left), Some(right)) = (node.field("left"), node.field("right")) else {
                return Ok(None);
            };
            let truth =
                |side: Node<'t>| operand(unwrap(side), &self.booleans, binary, |side| self.constant_boolean(side));
            if let (Some(left), Some(right)) = (truth(left)?, truth(right)?) {
                return Ok(match operator {
                    "&&" | "&" => Some(left && right),
                    "||" | "|" => Some(left || right),
                    "^" | "!=" => Some(left != right),
                    "==" => Some(left == right),
                    _ => None,
                });
            }
            if !matches!(operator, "<" | "<=" | ">" | ">=" | "==" | "!=") {
                return Ok(None);
            }
            let Some(left) = self.constant_number(left) else {
                return Ok(None);
            };
            let Some(right) = self.constant_number(right) else {
                return Ok(None);
            };
            Ok(match infix(operator, left, right) {
                Ok(Some(Constant::Bool(value))) => Some(value),
                _ => None,
            })
        })
    }

    /// Whether a string literal is added on the left spine of `+` under `top`: a long chain of string pieces is one
    /// deep left spine, walked once without recursion. Unknown when a `+` on the spine has no left operand.
    pub(super) fn string_spine(&self, top: Node) -> Option<bool> {
        let mut walked = Vec::new();
        let mut spine = top;
        let mut found = Some(false);
        while self.plus(spine) {
            if let Some(&known) = self.spines.borrow().get(&spine.id()) {
                found = known;
                break;
            }
            walked.push(spine);
            if spine
                .field("right")
                .is_some_and(|right| right.kind() == "string_literal")
            {
                found = Some(true);
                break;
            }
            if let Some(left) = spine.field("left") {
                spine = left;
            } else {
                found = None;
                break;
            }
        }
        let mut spines = self.spines.borrow_mut();
        for node in walked {
            spines.insert(node.id(), found);
        }
        found
    }

    /// Whether `node` is a `+` of a string chain.
    fn plus(&self, node: Node) -> bool {
        binary(node)
            && node
                .field("operator")
                .is_some_and(|operator| self.file.text_of(operator) == "+")
    }

    /// The value of a `+` chain of strings. The leaves of the chain under `top` are read left to right until one is
    /// not a constant string, into one buffer; each `+` keeps where its value starts and ends in it. A chain asked
    /// level by level from the bottom keeps growing the buffer of the level under it.
    pub(super) fn folded_string(&self, top: Node) -> Option<String> {
        if !self.strings.borrow().contains_key(&top.id()) {
            self.fold_string(top);
        }
        let (buffer, start, end) = self.strings.borrow().get(&top.id()).cloned().flatten()?;
        let text = buffer.borrow()[start..end].to_string();
        Some(text)
    }

    fn fold_string(&self, top: Node) {
        let mut joined = Joined::default();
        let mut stack = vec![Step::Enter(top)];
        while let Some(step) = stack.pop() {
            match step {
                Step::Enter(node) if self.plus(node) && !self.strings.borrow().contains_key(&node.id()) => {
                    let (Some(left), Some(right)) = (node.field("left"), node.field("right")) else {
                        self.strings.borrow_mut().insert(node.id(), None);
                        break;
                    };
                    stack.push(Step::Leave(node, joined.length()));
                    stack.push(Step::Enter(unwrap(right)));
                    stack.push(Step::Enter(unwrap(left)));
                }
                Step::Enter(node) => {
                    if !self.piece(node).is_some_and(|piece| joined.add(piece)) {
                        break;
                    }
                }
                Step::Leave(node, start) => {
                    let buffer = joined.buffer.clone().expect("a + has read its operands");
                    let end = buffer.borrow().len();
                    let text = (buffer, start.unwrap_or(joined.first), end);
                    self.strings.borrow_mut().insert(node.id(), Some(text));
                }
            }
        }
        for step in stack {
            if let Step::Leave(node, _) = step {
                self.strings.borrow_mut().insert(node.id(), None);
            }
        }
        self.strings.borrow_mut().entry(top.id()).or_insert(None);
    }

    /// The text of an operand that is not a `+` still to be read.
    fn piece(&self, node: Node) -> Option<Piece> {
        let known = self.strings.borrow().get(&node.id()).cloned();
        known.unwrap_or_else(|| {
            let text = self.constant_string(node)?;
            let end = text.len();
            Some((Rc::new(RefCell::new(text)), 0, end))
        })
    }
}
