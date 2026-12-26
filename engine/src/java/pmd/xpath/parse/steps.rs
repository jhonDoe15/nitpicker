//! Paths and their steps.
use super::lexer::Tok;
use super::shape::deepened;
use super::syntax::{Axis, Expr, Test};
use super::{Parsed, Parser, boxed};
use crate::java::pmd::xpath::quick::names::Name;

/// Words that end a path unless they are called or name an axis.
const RESERVED: &[&str] = &[
    "or",
    "and",
    "div",
    "idiv",
    "mod",
    "to",
    "eq",
    "ne",
    "lt",
    "le",
    "gt",
    "ge",
    "is",
    "union",
    "intersect",
    "except",
    "return",
    "satisfies",
    "then",
    "else",
    "in",
];
/// The tests for a kind of node, written like calls.
const KINDS: &[&str] = &[
    "node",
    "text",
    "element",
    "attribute",
    "comment",
    "processing-instruction",
    "document-node",
];
const AXES: &[(&str, Axis)] = &[
    ("child", Axis::Child),
    ("descendant", Axis::Descendant),
    ("descendant-or-self", Axis::DescendantOrSelf),
    ("parent", Axis::Parent),
    ("ancestor", Axis::Ancestor),
    ("ancestor-or-self", Axis::AncestorOrSelf),
    ("following-sibling", Axis::FollowingSibling),
    ("preceding-sibling", Axis::PrecedingSibling),
    ("following", Axis::Following),
    ("preceding", Axis::Preceding),
    ("attribute", Axis::Attribute),
    ("self", Axis::Own),
];

impl Parser {
    fn starts_step(&self) -> bool {
        match self.peek() {
            Tok::Name(word) => !RESERVED.contains(&word.as_str()) || matches!(self.ahead(1), Tok::Sym("(" | "::")),
            Tok::Int(_) | Tok::Real(_) | Tok::Text(_) => true,
            Tok::Sym(symbol) => matches!(*symbol, "(" | "@" | "." | ".." | "$" | "*" | "?" | "["),
            Tok::End => false,
        }
    }

    pub fn path(&mut self) -> Parsed {
        let mut left = if self.take("/") {
            if !self.starts_step() {
                return Ok(Expr::Root);
            }
            Expr::Path(boxed(Expr::Root), boxed(self.step()?))
        } else if self.take("//") {
            self.below(Expr::Root)?
        } else {
            self.step()?
        };
        loop {
            if self.take("/") {
                left = Expr::Path(boxed(left), boxed(self.step()?));
            } else if self.take("//") {
                left = self.below(left)?;
            } else {
                return Ok(left);
            }
        }
    }

    /// `left//step`. When the step looks at children and no predicate of it depends on a position,
    /// it is the same as `left/descendant::step`, which the tree answers from its index of node names.
    fn below(&mut self, left: Expr) -> Parsed {
        let from = self.at;
        let step = self.step()?;
        let positional = self.tokens[from..self.at].iter().any(
            |token| matches!(token, Tok::Name(name) if matches!(name.trim_start_matches("fn:"), "position" | "last")),
        );
        match deepened(step, !positional) {
            Ok(direct) => Ok(Expr::Path(boxed(left), boxed(direct))),
            Err(step) => {
                let all = Expr::Path(
                    boxed(left),
                    boxed(Expr::Step(Axis::DescendantOrSelf, Test::Any, Vec::new().into())),
                );
                Ok(Expr::Path(boxed(all), boxed(step)))
            }
        }
    }

    fn predicates(&mut self) -> Result<Vec<Expr>, String> {
        let mut all = Vec::new();
        while self.take("[") {
            all.push(self.expr()?);
            self.expect("]")?;
        }
        Ok(all)
    }

    fn test(&mut self) -> Result<Test, String> {
        if self.take("*") {
            return Ok(Test::Wild);
        }
        let name = self.name()?;
        if KINDS.contains(&name.as_str()) && self.take("(") {
            return self.kind_test(&name);
        }
        Ok(if name == "*:*" {
            Test::Wild
        } else {
            Test::Named(Name::new(&name))
        })
    }

    fn kind_test(&mut self, kind: &str) -> Result<Test, String> {
        let inner = if self.sym(")") { None } else { Some(self.test()?) };
        self.expect(")")?;
        Ok(match kind {
            "node" => Test::Any,
            "element" | "attribute" => inner.unwrap_or(Test::Wild),
            _ => Test::Nothing,
        })
    }

    fn step(&mut self) -> Parsed {
        if self.take("..") {
            return self.step_along(Axis::Parent, Test::Any);
        }
        if self.take("@") {
            let test = self.test()?;
            return self.step_along(Axis::Attribute, test);
        }
        if let (Tok::Name(name), Tok::Sym("::")) = (self.peek(), self.ahead(1)) {
            let known = AXES.iter().find(|(known, _)| known == name);
            let (_, axis) = known.ok_or_else(|| format!("unknown axis {name}"))?;
            self.at += 2;
            let test = self.test()?;
            return self.step_along(*axis, test);
        }
        if self.starts_primary() {
            let base = self.primary()?;
            return self.applied(base);
        }
        let test = self.test()?;
        self.step_along(Axis::Child, test)
    }

    fn step_along(&mut self, axis: Axis, test: Test) -> Parsed {
        let predicates = self.predicates()?;
        Ok(Expr::Step(axis, test, predicates.into()))
    }

    /// Whether a value comes next rather than the name of a node.
    fn starts_primary(&self) -> bool {
        match (self.peek(), self.ahead(1)) {
            (Tok::Name(name), Tok::Sym("(")) => !KINDS.contains(&name.as_str()),
            (Tok::Name(name), Tok::Sym("{")) => matches!(name.as_str(), "map" | "array"),
            (Tok::Name(_), next) => *next == Tok::Sym("#"),
            (first, _) => *first != Tok::Sym("*"),
        }
    }

    /// The predicates, calls and look-ups written behind a value.
    fn applied(&mut self, mut base: Expr) -> Parsed {
        loop {
            if self.take("[") {
                let predicate = self.expr()?;
                self.expect("]")?;
                base = Expr::Filter(boxed(base), boxed(predicate));
            } else if self.sym("(") {
                base = Expr::Dynamic(boxed(base), self.arguments()?);
            } else if self.take("?") {
                base = Expr::Lookup(boxed(base), self.key()?);
            } else {
                return Ok(base);
            }
        }
    }
}
