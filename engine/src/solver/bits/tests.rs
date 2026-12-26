//! Random questions over two 4-bit numbers, checked against every pair of values, and questions about single bits
//! that a search over sums leaves open.
use super::answered;
use super::sat::{Lit, Sat};
use crate::solver::theory::Outcome;
use crate::solver::{Options, Verdict, WORK_LIMIT, Work, decide, question};
use crate::typescript::rules::logic_terms::{Term, logical, not};

const STEPS: u64 = 3_000_000;
const OPERATORS: [&str; 11] = ["+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>", ">>>"];
const RELATIONS: [&str; 6] = ["<", "<=", ">", ">=", "===", "!=="];

struct Dice(u64);

impl Dice {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }
}

fn sized(mut term: Term, bits: u32, signed: bool) -> Term {
    (term.bits, term.signed) = (Some(bits), signed);
    term
}

fn name(text: &str, bits: u32, signed: bool) -> Term {
    sized(Term::new("name", Some(text), Vec::new()), bits, signed)
}

fn literal(value: i64, bits: u32, signed: bool) -> Term {
    sized(Term::new("literal", Some(&value.to_string()), Vec::new()), bits, signed)
}

fn binary(operator: &str, left: Term, right: Term) -> Term {
    Term::new("binary", Some(operator), vec![left, right])
}

fn number(dice: &mut Dice, depth: usize) -> Term {
    let (bits, signed) = ([4, 4, 8][dice.below(3)], dice.below(2) == 0);
    match dice.below(if depth == 0 { 3 } else { 10 }) {
        0 => name("a", 4, true),
        1 => name("b", 4, false),
        2 => literal(dice.below(20) as i64 - 4, bits, signed),
        3 => sized(
            Term::new("unary", Some(["-", "~"][dice.below(2)]), vec![number(dice, depth - 1)]),
            bits,
            signed,
        ),
        4 => sized(
            Term::new("cast", Some("cast"), vec![number(dice, depth - 1)]),
            bits,
            signed,
        ),
        5 => sized(Term::new("abs", None, vec![number(dice, depth - 1)]), bits, signed),
        6 => {
            let parts = vec![relation(dice, 0), number(dice, depth - 1), number(dice, depth - 1)];
            sized(Term::new("conditional", None, parts), bits, signed)
        }
        _ => {
            let (left, right) = (number(dice, depth - 1), number(dice, depth - 1));
            sized(
                binary(OPERATORS[dice.below(OPERATORS.len())], left, right),
                bits,
                signed,
            )
        }
    }
}

fn relation(dice: &mut Dice, depth: usize) -> Term {
    let (left, right) = (number(dice, depth), number(dice, depth));
    binary(RELATIONS[dice.below(RELATIONS.len())], left, right)
}

fn read(value: i64, bits: u32, signed: bool) -> i64 {
    let low = value & ((1 << bits) - 1);
    if signed && low >> (bits - 1) == 1 {
        low - (1 << bits)
    } else {
        low
    }
}

fn calculated(operator: &str, left: i64, right: i64, bits: u32, signed: bool) -> i64 {
    let (first, second) = (read(left, bits, signed), read(right, bits, signed));
    let count = right & i64::from(bits - 1);
    match operator {
        "+" => first + second,
        "-" => first - second,
        "*" => first * second,
        "/" if second == 0 => {
            if first < 0 {
                1
            } else {
                -1
            }
        }
        "/" => first / second,
        "%" if second == 0 => first,
        "%" => first % second,
        "&" => first & second,
        "|" => first | second,
        "^" => first ^ second,
        "<<" => first << count,
        ">>" => read(left, bits, true) >> count,
        _ => read(left, bits, false) >> count,
    }
}

fn value(term: &Term, pair: (i64, i64)) -> i64 {
    let (bits, signed) = (term.bits.expect("a width"), term.signed);
    let of = |index: usize| value(&term.children[index], pair);
    let text = term.value().unwrap_or("");
    let made = match term.kind {
        "name" => {
            if text == "a" {
                pair.0
            } else {
                pair.1
            }
        }
        "literal" => text.parse().expect("a number"),
        "unary" => {
            if text == "-" {
                -of(0)
            } else {
                !of(0)
            }
        }
        "cast" => of(0),
        "abs" => read(of(0), bits, true).abs(),
        "conditional" => of(if truth(&term.children[0], pair) { 1 } else { 2 }),
        _ => calculated(text, of(0), of(1), bits, signed),
    };
    read(made, bits, signed)
}

fn truth(term: &Term, pair: (i64, i64)) -> bool {
    let signed = term.children.iter().any(|child| child.signed);
    let of = |index: usize| read(value(&term.children[index], pair), 32, signed);
    let (left, right) = (of(0), of(1));
    match term.value().expect("a relation") {
        "<" => left < right,
        "<=" => left <= right,
        ">" => left > right,
        ">=" => left >= right,
        "===" => left == right,
        _ => left != right,
    }
}

#[test]
fn random_questions_are_answered_as_trying_every_value_answers_them() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut tally = [0, 0];
    for _ in 0..1_500 {
        let (known, asked_term) = (relation(&mut dice, 2), relation(&mut dice, 2));
        let known_terms = std::slice::from_ref(&known);
        let (encoding, facts, asked) =
            question(known_terms, &asked_term, Options::default(), &Work::new(WORK_LIMIT)).expect("encodes");
        for holds in [true, false] {
            let pairs = || (-8..8).flat_map(|a| (0..16).map(move |b| (a, b)));
            let can = pairs().any(|pair| truth(&known, pair) && truth(&asked_term, pair) == holds);
            let expected = if can {
                Outcome::Satisfiable
            } else {
                Outcome::Unsatisfiable
            };
            let (outcome, model) = answered(&encoding, &facts, &asked, holds, STEPS);
            assert!(
                outcome == expected && model.is_some() == can,
                "{known:?} {asked_term:?} {holds}: {outcome:?}"
            );
            tally[usize::from(can)] += 1;
        }
    }
    assert!(tally.iter().all(|count| *count > 300), "{tally:?}");
}

#[test]
fn questions_about_single_bits_are_decided() {
    let int = |text: &str| name(text, 32, true);
    let whole = |value: i64| literal(value, 32, true);
    let made = |operator: &str, left: Term, right: Term| sized(binary(operator, left, right), 32, true);
    let equal = |left: Term, right: Term| binary("===", left, right);
    let decided = |known: &[Term], claim: &Term| decide(known, claim, Options::default());
    let twice = made("^", made("^", int("x"), int("y")), int("y"));
    assert_eq!(decided(&[], &equal(twice, int("x"))), Verdict::True);
    let high = || made(">>>", int("h"), whole(16));
    let mixed = made(">>>", made("^", int("h"), high()), whole(16));
    assert_eq!(decided(&[], &equal(mixed, high())), Verdict::True);
    let pinned = [equal(int("x"), whole(12)), equal(int("y"), whole(10))];
    assert_eq!(
        decided(&pinned, &equal(made("&", int("x"), int("y")), whole(8))),
        Verdict::True
    );
    let byte = || name("a", 8, true);
    let square = made("<<", made("*", byte(), byte()), whole(2));
    assert_eq!(decided(&[], &not(equal(square, whole(32)))), Verdict::True);
}

#[test]
fn a_number_without_limits_is_found_but_never_ruled_out() {
    let plain = || Term::new("name", Some("n"), Vec::new());
    let far = |operator: &str| {
        binary(
            operator,
            plain(),
            Term::new("literal", Some("9007199254740991"), Vec::new()),
        )
    };
    let known = [binary(">", plain(), name("x", 8, true))];
    for (claim, outcome) in [(far(">"), Outcome::Unknown), (far("<"), Outcome::Satisfiable)] {
        let (encoding, facts, asked) =
            question(&known, &claim, Options::default(), &Work::new(WORK_LIMIT)).expect("encodes");
        assert_eq!(answered(&encoding, &facts, &asked, true, STEPS).0, outcome);
    }
}

fn text(value: &str) -> Term {
    Term::new("literal", Some(&format!("\"string:\\\"{value}\\\"\"")), Vec::new())
}

fn is_text(value: &str) -> Term {
    binary("===", Term::new("name", Some("s"), Vec::new()), text(value))
}

#[test]
fn many_pairs_of_a_text_and_a_number_take_few_steps() {
    let pair = |index: i64| {
        let count = binary("===", name("n", 32, true), literal(index, 32, true));
        logical(Some("&&"), vec![is_text(&format!("k{index}")), count])
    };
    let known: Vec<Term> = (0..24).map(|index| not(pair(index))).collect();
    for (claim, holds) in [(pair(24), true), (pair(24), false), (pair(3), false)] {
        let (encoding, facts, asked) =
            question(&known, &claim, Options::default(), &Work::new(WORK_LIMIT)).expect("encodes");
        assert_eq!(
            answered(&encoding, &facts, &asked, holds, 20_000).0,
            Outcome::Satisfiable
        );
    }
    assert_eq!(decide(&known, &pair(3), Options::default()), Verdict::False);
}

#[test]
fn a_text_that_has_to_be_a_small_number_is_still_found() {
    let known = [
        binary("===", Term::new("name", Some("s"), Vec::new()), name("n", 8, true)),
        is_text("k"),
    ];
    let small = binary("<", name("n", 8, true), literal(3, 8, true));
    for holds in [true, false] {
        let (encoding, facts, asked) =
            question(&known, &small, Options::default(), &Work::new(WORK_LIMIT)).expect("encodes");
        assert_eq!(
            answered(&encoding, &facts, &asked, holds, STEPS).0,
            Outcome::Satisfiable
        );
    }
}

#[test]
fn a_decimal_beside_whole_numbers_leaves_them_to_the_bits() {
    let decimal = |value: &str| Term::new("literal", Some(value), Vec::new());
    let ratio = || Term::new("name", Some("ratio"), Vec::new());
    let either = |left: Term, right: Term| logical(Some("||"), vec![left, right]);
    let decided = |known: &[Term], claim: &Term| decide(known, claim, Options::default());
    for bits in [32, 64] {
        let whole = |value: i64| literal(value, bits, true);
        let made = |operator: &str, left: &str, right: &str| {
            let sides = [left, right].map(|side| name(side, bits, true));
            sized(Term::new("binary", Some(operator), sides.into()), bits, true)
        };
        let equal = |left: Term, right: Term| binary("===", left, right);
        let common = || made("&", "n", "m");
        let filled = ["n", "m"].map(|side| binary(">", name(side, bits, true), whole(0)));
        let known: Vec<Term> = [binary("<", ratio(), decimal("1"))].into_iter().chain(filled).collect();
        assert_eq!(decided(&known, &binary(">=", common(), whole(0))), Verdict::True);
        assert_eq!(decided(&known, &equal(common(), whole(3))), Verdict::Open);
        let below_two = binary("<", ratio(), decimal("2"));
        let either_way = either(below_two, equal(common(), whole(3)));
        assert_eq!(decided(&known, &either_way), Verdict::True);
        let same = [
            binary("<", ratio(), name("n", bits, true)),
            equal(name("n", bits, true), name("k", bits, true)),
        ];
        assert_eq!(
            decided(&same, &equal(made("%", "n", "m"), made("%", "k", "m"))),
            Verdict::True
        );
    }
    let square = sized(binary("*", name("n", 32, true), name("n", 32, true)), 32, true);
    let never = not(binary("===", square, literal(5, 32, true)));
    let claim = either(never, binary("<", ratio(), decimal("0.5")));
    assert_eq!(decided(&[], &claim), Verdict::True);
}

/// Every one of `birds` sits in one of `holes`, no two in the same one.
fn pigeons(birds: usize, holes: usize) -> Sat {
    let mut sat = Sat::new();
    let sits: Vec<Vec<Lit>> = (0..birds)
        .map(|_| (0..holes).map(|_| sat.variable()).collect())
        .collect();
    for bird in &sits {
        sat.require(bird);
    }
    for hole in 0..holes {
        for bird in 0..birds {
            (0..bird).for_each(|other| sat.require(&[!sits[bird][hole], !sits[other][hole]]));
        }
    }
    sat
}

#[test]
fn the_search_learns_restarts_forgets_and_gives_up() {
    assert_eq!(pigeons(8, 8).solved(STEPS), Some(true));
    assert_eq!(pigeons(8, 7).solved(100 * STEPS), Some(false));
    assert_eq!(pigeons(8, 7).solved(1_000), None);
}
