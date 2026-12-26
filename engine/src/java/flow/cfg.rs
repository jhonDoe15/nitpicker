//! Lowers a body to basic blocks. Each block lists the nodes evaluated in it, in evaluation order: every
//! expression after its operands, plus the declarations that bind a name. `&&`, `||`, `!`, `?:` and `switch`
//! become branches, so a fact learnt from a test holds only on the side it was learnt on.
mod conditions;
mod expressions;
mod loops;
mod statements;
mod switches;
mod tries;

use crate::engine::source::{SourceFile, named_children};
use std::collections::HashMap;
use tree_sitter::Node;

/// What a call does once it has returned, as NullAway's flow graph adds it after the call: throws unless the
/// argument at a position holds, throws when it holds, or always throws. Positions count the written arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    Unless(usize),
    When(usize),
    Always,
}

pub enum Exit<'t> {
    End,
    Jump(usize),
    /// A test that was evaluated as the last step: where to go when it holds and when it does not.
    Branch(Node<'t>, usize, usize),
    Any(Vec<usize>),
}

/// A handler block and the types it catches; no types means everything (a `finally`).
#[derive(Clone)]
pub struct Catch<'t> {
    pub block: usize,
    pub types: Vec<Node<'t>>,
}

pub struct Block<'t> {
    pub steps: Vec<Node<'t>>,
    pub exit: Exit<'t>,
    /// Handler blocks an exception thrown in this block can reach.
    /// Enclosing `try` statements, innermost first, each with its handlers in order.
    pub catches: Vec<Vec<Catch<'t>>>,
    /// A `finally` body is lowered once for leaving normally and once for leaving by an exception; blocks of
    /// the second lowering carry their own number, so the same node can hold a value per lowering.
    pub copy: usize,
}

pub struct Cfg<'t> {
    pub blocks: Vec<Block<'t>>,
    /// For a `switch` used as a value: the expressions that give its result.
    pub results: HashMap<usize, Vec<Node<'t>>>,
    /// The block the body falls out of when it runs to its end.
    pub end: usize,
    /// The blocks that end with a `return`, after the `finally` bodies it passes through.
    pub returns: Vec<usize>,
}

struct Target {
    label: Option<String>,
    breaks: usize,
    continues: Option<usize>,
    /// A plain `break` stops here: loops and switches, not labelled blocks.
    plain: bool,
    /// How many `finally` bodies were open where the target was set up.
    finals: usize,
}

/// Whether the test of an `assert` runs.
#[derive(Clone, Copy, PartialEq)]
enum Assertions {
    Off,
    On,
    /// They may or may not be switched on: the test runs on one path and is skipped on the other.
    Either,
}

struct Setup<'f> {
    file: &'f SourceFile,
    guards: &'f dyn Fn(Node) -> Vec<Guard>,
    assertions: Assertions,
    /// A `switch` without `default` that still matches every value, such as all constants of an enum. In `Either`
    /// mode: a `switch` whose last case the Checker Framework takes without a test when there is no `default`.
    covered: &'f dyn Fn(Node) -> bool,
}

struct Builder<'t, 'f> {
    setup: Setup<'f>,
    cfg: Cfg<'t>,
    current: usize,
    targets: Vec<Target>,
    handlers: Vec<Vec<Catch<'t>>>,
    label: Option<String>,
    switches: Vec<(usize, usize)>,
    copy: usize,
    copies: usize,
    /// The `finally` clauses around the statement being lowered, outermost first, each with the number of
    /// handler frames that were open outside its `try`.
    finals: Vec<(Node<'t>, usize)>,
}

const TYPE_PARTS: &[&str] = &[
    "type_identifier",
    "generic_type",
    "scoped_type_identifier",
    "integral_type",
    "floating_point_type",
    "boolean_type",
    "void_type",
    "array_type",
    "dimensions",
    "type_arguments",
    "annotation",
    "marker_annotation",
    "modifiers",
    "class_body",
    "annotated_type",
    "line_comment",
    "block_comment",
    "type_parameters",
    "superclass",
    "super_interfaces",
];
const NESTED: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

pub fn unwrap(node: Node) -> Node {
    crate::engine::source::unparenthesized(node)
}

/// The graph of a method, constructor or initializer body, a lambda body, or a field's initial value.
/// `guards` gives what a call does after it returns (Guava's `checkState` throws unless its first argument holds).
pub fn build<'t>(file: &SourceFile, body: Node<'t>, guards: &dyn Fn(Node) -> Vec<Guard>) -> Cfg<'t> {
    build_with(file, body, guards, false)
}

/// The same graph; with `assertions`, the test of an `assert` is run before the statement's own step, and where
/// it fails its message is made and the statement ends the method as a `throw` would.
pub fn build_with<'t>(
    file: &SourceFile,
    body: Node<'t>,
    guards: &dyn Fn(Node) -> Vec<Guard>,
    assertions: bool,
) -> Cfg<'t> {
    let setup = Setup {
        file,
        guards,
        assertions: if assertions { Assertions::On } else { Assertions::Off },
        covered: &|_| false,
    };
    setup.lowered(body)
}

/// The same graph with assertions neither assumed on nor off, as Error Prone builds it: after an `assert`, what holds
/// is what both paths agree on. A `switch` that `covered` accepts never leaves without taking a case.
pub fn build_either<'t>(file: &SourceFile, body: Node<'t>, covered: &dyn Fn(Node) -> bool) -> Cfg<'t> {
    let setup = Setup {
        file,
        guards: &|_| Vec::new(),
        assertions: Assertions::Either,
        covered,
    };
    setup.lowered(body)
}

impl Setup<'_> {
    fn lowered(self, body: Node<'_>) -> Cfg<'_> {
        let mut builder = Builder {
            setup: self,
            cfg: Cfg {
                blocks: Vec::new(),
                results: HashMap::new(),
                end: 0,
                returns: Vec::new(),
            },
            finals: Vec::new(),
            current: 0,
            targets: Vec::new(),
            handlers: Vec::new(),
            label: None,
            switches: Vec::new(),
            copy: 0,
            copies: 0,
        };
        builder.block();
        if matches!(body.kind(), "block" | "constructor_body") {
            builder.statement(body);
        } else {
            builder.expression(body);
        }
        builder.cfg.end = builder.current;
        builder.cfg
    }
}

impl<'t> Builder<'t, '_> {
    fn block(&mut self) -> usize {
        let catches = self.handlers.iter().rev().cloned().collect();
        self.cfg.blocks.push(Block {
            steps: Vec::new(),
            exit: Exit::End,
            catches,
            copy: self.copy,
        });
        self.cfg.blocks.len() - 1
    }
    fn field(node: Node<'t>, name: &str) -> Node<'t> {
        node.child_by_field_name(name).expect("a part the grammar requires")
    }
    fn step(&mut self, node: Node<'t>) {
        self.cfg.blocks[self.current].steps.push(node);
    }
    fn leave(&mut self, exit: Exit<'t>) {
        self.cfg.blocks[self.current].exit = exit;
    }
    fn jump(&mut self, to: usize) {
        self.leave(Exit::Jump(to));
    }
    /// After a statement that does not fall through: what follows cannot be reached.
    fn dead(&mut self) {
        self.current = self.block();
    }
    /// Goes on in the block at `at`.
    fn enter(&mut self, at: usize) {
        self.jump(at);
        self.current = at;
    }
    /// Starts the body of a handler block, in a block of its own.
    fn handle(&mut self, handler: usize) {
        let inner = self.block();
        self.cfg.blocks[handler].exit = Exit::Jump(inner);
        self.current = inner;
    }
    fn text(&self, node: Node) -> &str {
        self.setup.file.text_of(node)
    }

    /// Evaluates the operands inside a node that is not itself a step.
    fn parts(&mut self, node: Node<'t>) {
        for part in named_children(node) {
            if TYPE_PARTS.contains(&part.kind()) {
                continue;
            }
            if matches!(
                part.kind(),
                "argument_list" | "dimensions_expr" | "array_initializer" | "element_value_array_initializer"
            ) {
                self.parts(part);
            } else {
                self.expression(part);
            }
        }
    }
}
