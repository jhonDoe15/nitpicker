//! What a product of two unknowns must obey, said with sums only: its sign, and the planes it lies above or below.
use super::lower::{Definition, Lowering, Nnf, any};
use crate::solver::numbers::Rational;
use crate::solver::theory::{Linear, Relation};

fn sum(parts: &[(usize, Rational)], constant: Rational) -> Linear {
    let mut form = Linear {
        constant,
        ..Linear::default()
    };
    for (unknown, weight) in parts {
        let total = form
            .terms
            .get(unknown)
            .map_or_else(|| weight.clone(), |known| known.add(weight));
        form.terms.insert(*unknown, total);
    }
    form.terms.retain(|_, weight| !weight.is_zero());
    form
}

impl Lowering<'_> {
    fn sign(&mut self, unknown: usize, positive: bool, holds: bool) -> Nnf {
        let weight = Rational::whole(if positive { -1 } else { 1 });
        self.bound(sum(&[(unknown, weight)], Rational::zero()), Relation::Below, holds)
    }

    fn zero(&mut self, unknown: usize, holds: bool) -> Nnf {
        self.bound(Linear::of_variable(unknown), Relation::Equal, holds)
    }

    /// A zero factor gives zero; otherwise the signs of the factors give the sign of the product.
    pub fn sign_lemmas(&mut self, Definition { product, left, right }: Definition) -> Vec<Nnf> {
        let mut lemmas = vec![
            any(vec![self.zero(left, false), self.zero(product, true)]),
            any(vec![self.zero(right, false), self.zero(product, true)]),
        ];
        for (left_positive, right_positive) in [(true, true), (false, false), (true, false), (false, true)] {
            let outcome = self.sign(product, left_positive == right_positive, true);
            lemmas.push(any(vec![
                self.sign(left, left_positive, false),
                self.sign(right, right_positive, false),
                outcome,
            ]));
        }
        lemmas
    }

    /// `(left - a) * (right - b)` is at least zero when both factors lie on the same side of the point, at most zero otherwise.
    pub fn tangent_lemmas(
        &mut self,
        Definition { product, left, right }: Definition,
        a: &Rational,
        b: &Rational,
    ) -> Vec<Nnf> {
        let one = Rational::one();
        let plane = [(right, a.clone()), (left, b.clone())];
        let above = sum(
            &[plane[0].clone(), plane[1].clone(), (product, one.neg())],
            a.mul(b).neg(),
        );
        let below = above.negated();
        let mut lemmas = Vec::new();
        for (left_below, right_below) in [(true, true), (false, false), (true, false), (false, true)] {
            let side = |unknown: usize, point: &Rational, under: bool| {
                let weight = if under { one.clone() } else { one.neg() };
                sum(&[(unknown, weight.clone())], point.mul(&weight).neg())
            };
            let first = self.bound(side(left, a, left_below), Relation::Below, true);
            let second = self.bound(side(right, b, right_below), Relation::Below, true);
            let plane_side = if left_below == right_below {
                above.clone()
            } else {
                below.clone()
            };
            lemmas.push(any(vec![first, second, self.bound(plane_side, Relation::AtMost, true)]));
        }
        lemmas
    }

    fn equal(&mut self, one: usize, other: usize, holds: bool) -> Nnf {
        let weight = Rational::one();
        self.bound(
            sum(&[(one, weight.clone()), (other, weight.neg())], Rational::zero()),
            Relation::Equal,
            holds,
        )
    }

    /// Two products whose factors are equal, in either order, are equal.
    pub fn agreement_lemmas(&mut self, one: Definition, other: Definition) -> Vec<Nnf> {
        let orders = [(other.left, other.right), (other.right, other.left)];
        orders
            .map(|(left, right)| {
                any(vec![
                    self.equal(one.left, left, false),
                    self.equal(one.right, right, false),
                    self.equal(one.product, other.product, true),
                ])
            })
            .into()
    }

    /// When the whole-number factor `factor` has the value `value`, the product is that many times the other factor.
    pub fn value_lemma(&mut self, product: usize, factor: usize, other: usize, value: &Rational) -> Nnf {
        let one = Rational::one();
        let under = self.bound(sum(&[(factor, one.clone())], value.neg()), Relation::Below, true);
        let over = self.bound(sum(&[(factor, one.neg())], value.clone()), Relation::Below, true);
        let scaled = self.bound(
            sum(&[(product, one), (other, value.neg())], Rational::zero()),
            Relation::Equal,
            true,
        );
        any(vec![under, over, scaled])
    }
}
