//! refa's `JS.Parser`: an element of the regexpp-shaped pattern as refa's RE AST, with the same simplifications,
//! backreference resolution and node count, so that its node limit gives up where refa gives up.
mod made;
mod refs;
pub mod words;

use super::Fail;
use super::tree::{Concat, Element, Expression, Span};
use crate::typescript::rules::regexp::analysis::chars::env::{self, Env};
use crate::typescript::rules::regexp::analysis::{Flags, matches_backward};
use crate::typescript::rules::regexp::ast::{Id, Kind, Pattern};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use words::Word;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backreferences {
    Throw,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Assertions {
    Parse,
    Throw,
}

/// `ParseOptions`.
#[derive(Clone, Copy)]
pub struct Options {
    pub backreferences: Backreferences,
    pub assertions: Assertions,
    pub max_nodes: usize,
}

impl Options {
    pub fn new(backreferences: Backreferences, assertions: Assertions) -> Options {
        Options {
            backreferences,
            assertions,
            max_nodes: 10_000,
        }
    }
}

const MAX_BACKREFERENCE_WORDS: usize = 100;

#[derive(Clone)]
struct Context {
    backreferences: Backreferences,
    assertions: Assertions,
    simplify: bool,
    nodes: Rc<Cell<usize>>,
    limit: usize,
    backward: bool,
    resolved: Rc<HashMap<Id, Word>>,
}

impl Context {
    /// `NodeCreator`: one more node, refused past the limit.
    fn node(&self) -> Result<(), Fail> {
        self.nodes.set(self.nodes.get() + 1);
        if self.nodes.get() > self.limit {
            Err(Fail::Thrown)
        } else {
            Ok(())
        }
    }
}

/// What making an element comes to: nothing can match (`EMPTY_SET`), only the empty word (`EMPTY_CONCAT`), or a node.
enum Made {
    EmptySet,
    EmptyConcat,
    Node(Element),
}

pub struct Parser<'p> {
    pattern: &'p Pattern,
    flags: Flags,
    /// The maximum of the parser: Unicode only with the `u` flag, as refa reads `flags.unicode`.
    pub max: u32,
    env: &'static Env,
    constant: HashMap<Id, Option<Word>>,
}

impl<'p> Parser<'p> {
    pub fn new(pattern: &'p Pattern, flags: Flags) -> Parser<'p> {
        let env = env::of(flags.unicode || flags.unicode_sets, flags.ignore_case);
        let max = if flags.unicode { 0x10ffff } else { 0xffff };
        Parser {
            pattern,
            flags,
            max,
            env,
            constant: HashMap::new(),
        }
    }

    fn span(&self, id: Id) -> Span {
        let node = self.pattern.node(id);
        (node.start, node.end)
    }

    /// `parseElement`.
    pub fn parse(&mut self, id: Id, options: Options) -> Result<Expression, Fail> {
        let context = Context {
            backreferences: options.backreferences,
            assertions: options.assertions,
            simplify: true,
            nodes: Rc::new(Cell::new(0)),
            limit: options.max_nodes,
            backward: matches_backward(self.pattern, id),
            resolved: Rc::new(HashMap::new()),
        };
        self.expression(id, &context)
    }

    fn expression(&mut self, id: Id, context: &Context) -> Result<Expression, Fail> {
        let source = self.span(id);
        let alternatives = match self.pattern.node(id).kind {
            Kind::Alternative => self.alternatives(&[id], context)?,
            Kind::Pattern => self.alternatives(&self.pattern.node(id).children.clone(), context)?,
            _ => match self.element(id, context)? {
                Made::EmptySet => Vec::new(),
                Made::EmptyConcat => {
                    context.node()?;
                    vec![Concat {
                        elements: Vec::new(),
                        source,
                    }]
                }
                Made::Node(Element::Alternation { alternatives, .. }) if context.simplify => alternatives,
                Made::Node(made) => {
                    context.node()?;
                    vec![Concat {
                        elements: vec![made],
                        source,
                    }]
                }
            },
        };
        Ok(Expression { alternatives, source })
    }

    fn alternatives(&mut self, ids: &[Id], context: &Context) -> Result<Vec<Concat>, Fail> {
        let mut out = Vec::new();
        for id in ids {
            let Some(concat) = self.concatenation(*id, context)? else {
                continue;
            };
            match concat.elements.as_slice() {
                [Element::Alternation { alternatives, .. }] if context.simplify => out.extend(alternatives.clone()),
                _ => out.push(concat),
            }
        }
        Ok(out)
    }

    fn concatenation(&mut self, id: Id, context: &Context) -> Result<Option<Concat>, Fail> {
        let mut elements = self.pattern.node(id).children.clone();
        if context.backward {
            elements.reverse();
        }
        let Some(mut made) = self.elements(&elements, context)? else {
            return Ok(None);
        };
        if context.backward {
            made.reverse();
        }
        context.node()?;
        Ok(Some(Concat {
            elements: joined(made, context),
            source: self.span(id),
        }))
    }

    /// `_createElements`: a failing element only fails the alternative when the alternative stays.
    fn elements(&mut self, ids: &[Id], context: &Context) -> Result<Option<Vec<Element>>, Fail> {
        let mut out = Vec::new();
        let mut error = None;
        let mut index = 0;
        while index < ids.len() {
            let id = ids[index];
            index += 1;
            let made = match self.element(id, context) {
                Ok(made) => made,
                Err(Fail::Refused) => return Err(Fail::Refused),
                Err(fail) if !context.simplify => return Err(fail),
                Err(fail) => {
                    error.get_or_insert(fail);
                    continue;
                }
            };
            let made = match made {
                Made::EmptySet => return Ok(None),
                Made::EmptyConcat => continue,
                Made::Node(made) => made,
            };
            if self.pattern.node(id).kind == Kind::CapturingGroup {
                match self.resolve_group(id, &made, &ids[index..], context) {
                    Ok((resolved, skip)) => {
                        out.push(resolved);
                        index += skip;
                        continue;
                    }
                    Err(Fail::Refused) => return Err(Fail::Refused),
                    Err(Fail::Thrown) => {}
                }
            }
            out.push(made);
        }
        match error {
            Some(fail) => Err(fail),
            None => Ok(Some(out)),
        }
    }
}

/// `_setConcatenationElements`: single-alternative alternations are inlined.
fn joined(made: Vec<Element>, context: &Context) -> Vec<Element> {
    if !context.simplify {
        return made;
    }
    let mut out = Vec::new();
    for element in made {
        match element {
            Element::Alternation { mut alternatives, .. } if alternatives.len() == 1 => {
                out.append(&mut alternatives[0].elements);
            }
            other => out.push(other),
        }
    }
    out
}
