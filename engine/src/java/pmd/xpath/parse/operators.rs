//! The operators, from the one that binds loosest to the one that binds tightest.
use super::lexer::Tok;
use super::syntax::{Cmp, Expr, Math, Order, Sets};
use super::{Parsed, Parser, boxed};

#[derive(Clone, Copy)]
enum Comparing {
    General(Cmp),
    Single(Cmp),
    Nodes(Order),
}

const COMPARISONS: &[(&str, Comparing)] = &[
    ("=", Comparing::General(Cmp::Eq)),
    ("!=", Comparing::General(Cmp::Ne)),
    ("<", Comparing::General(Cmp::Lt)),
    ("<=", Comparing::General(Cmp::Le)),
    (">", Comparing::General(Cmp::Gt)),
    (">=", Comparing::General(Cmp::Ge)),
    ("eq", Comparing::Single(Cmp::Eq)),
    ("ne", Comparing::Single(Cmp::Ne)),
    ("lt", Comparing::Single(Cmp::Lt)),
    ("le", Comparing::Single(Cmp::Le)),
    ("gt", Comparing::Single(Cmp::Gt)),
    ("ge", Comparing::Single(Cmp::Ge)),
    ("is", Comparing::Nodes(Order::Same)),
    ("<<", Comparing::Nodes(Order::Before)),
    (">>", Comparing::Nodes(Order::After)),
];
const SUMS: &[(&str, Math)] = &[("+", Math::Add), ("-", Math::Sub)];
const PRODUCTS: &[(&str, Math)] = &[
    ("*", Math::Mul),
    ("div", Math::Div),
    ("idiv", Math::WholeDiv),
    ("mod", Math::Rest),
];
const UNIONS: &[(&str, Sets)] = &[("|", Sets::Union), ("union", Sets::Union)];
const COMMON: &[(&str, Sets)] = &[("intersect", Sets::Intersect), ("except", Sets::Except)];

impl Parser {
    /// The operator that comes next, if it is one of these; moves past it.
    fn take_operator<T: Copy>(&mut self, operators: &[(&str, T)]) -> Option<T> {
        let written = match self.peek() {
            Tok::Sym(symbol) => symbol,
            Tok::Name(word) => word.as_str(),
            _ => return None,
        };
        let (_, operator) = operators.iter().find(|(known, _)| *known == written)?;
        self.at += 1;
        Some(*operator)
    }

    /// Operands with operators of one strength between them, which group from the left.
    fn chain<T: Copy>(
        &mut self,
        operators: &[(&str, T)],
        operand: fn(&mut Parser) -> Parsed,
        join: fn(T, Box<Expr>, Box<Expr>) -> Expr,
    ) -> Parsed {
        let mut left = operand(self)?;
        while let Some(operator) = self.take_operator(operators) {
            left = join(operator, boxed(left), boxed(operand(self)?));
        }
        Ok(left)
    }

    pub fn or(&mut self) -> Parsed {
        self.chain(&[("or", ())], Parser::and, |(), left, right| Expr::Or(left, right))
    }

    fn and(&mut self) -> Parsed {
        self.chain(&[("and", ())], Parser::comparison, |(), left, right| {
            Expr::And(left, right)
        })
    }

    fn comparison(&mut self) -> Parsed {
        let left = self.concat()?;
        let Some(comparing) = self.take_operator(COMPARISONS) else {
            return Ok(left);
        };
        let (left, right) = (boxed(left), boxed(self.concat()?));
        Ok(match comparing {
            Comparing::General(cmp) => Expr::General(cmp, left, right),
            Comparing::Single(cmp) => Expr::Single(cmp, left, right),
            Comparing::Nodes(order) => Expr::Nodes(order, left, right),
        })
    }

    fn concat(&mut self) -> Parsed {
        self.chain(&[("||", ())], Parser::range, |(), left, right| {
            Expr::Concat(left, right)
        })
    }

    fn range(&mut self) -> Parsed {
        let left = self.additive()?;
        if self.take_word("to") {
            return Ok(Expr::Range(boxed(left), boxed(self.additive()?)));
        }
        Ok(left)
    }

    fn additive(&mut self) -> Parsed {
        self.chain(SUMS, Parser::multiplicative, Expr::Math)
    }

    fn multiplicative(&mut self) -> Parsed {
        self.chain(PRODUCTS, Parser::union, Expr::Math)
    }

    fn union(&mut self) -> Parsed {
        self.chain(UNIONS, Parser::intersect, Expr::Sets)
    }

    fn intersect(&mut self) -> Parsed {
        self.chain(COMMON, Parser::unary, Expr::Sets)
    }

    fn unary(&mut self) -> Parsed {
        if self.take("-") {
            return Ok(Expr::Negate(boxed(self.unary()?)));
        }
        if self.take("+") {
            return self.unary();
        }
        let mut left = self.path()?;
        while self.take("!") {
            left = Expr::Each(boxed(left), boxed(self.path()?));
        }
        Ok(left)
    }
}
