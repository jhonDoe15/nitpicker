//! Fixed-width numbers follow Java: the cases of `shared/logic/bitvectors/bitvectors.test.mts`.
use super::{Options, Verdict, decide};
use crate::typescript::rules::logic_terms::{Term, logical, not};

const INT: (u32, bool) = (32, true);
const LONG: (u32, bool) = (64, true);

fn sized(mut term: Term, (bits, signed): (u32, bool)) -> Term {
    term.bits = Some(bits);
    term.signed = signed;
    term
}

fn constant(text: &str, width: (u32, bool)) -> Term {
    if let Some(positive) = text.strip_prefix('-') {
        return negated(constant(positive, width), width);
    }
    sized(Term::new("literal", Some(text), Vec::new()), width)
}

fn int(value: i64) -> Term {
    constant(&value.to_string(), INT)
}

fn long(text: &str) -> Term {
    constant(text, LONG)
}

fn variable(name: &str, width: (u32, bool)) -> Term {
    sized(Term::new("name", Some(name), Vec::new()), width)
}

fn arithmetic(operator: &str, left: Term, right: Term, width: (u32, bool)) -> Term {
    sized(Term::new("binary", Some(operator), vec![left, right]), width)
}

fn negated(operand: Term, width: (u32, bool)) -> Term {
    sized(Term::new("unary", Some("-"), vec![operand]), width)
}

fn complement(operand: Term) -> Term {
    sized(Term::new("unary", Some("~"), vec![operand]), INT)
}

fn absolute(operand: Term) -> Term {
    sized(Term::new("abs", None, vec![operand]), INT)
}

fn cast(operand: Term, width: (u32, bool)) -> Term {
    sized(Term::new("cast", Some("cast"), vec![operand]), width)
}

fn relation(operator: &str, left: Term, right: Term) -> Term {
    Term::new("binary", Some(operator), vec![left, right])
}

fn equal(left: Term, right: Term) -> Term {
    relation("===", left, right)
}

fn holds(claim: &Term) -> Verdict {
    decide(&[], claim, Options::default())
}

fn int_min() -> Term {
    negated(int(2_147_483_648), INT)
}

fn long_min() -> Term {
    negated(long("9223372036854775808"), LONG)
}

#[test]
fn int_arithmetic_wraps_and_divides_as_java_does() {
    let max = || int(2_147_483_647);
    let claims = [
        equal(arithmetic("+", max(), int(1), INT), int_min()),
        equal(arithmetic("-", int_min(), int(1), INT), max()),
        equal(arithmetic("*", int_min(), int(-1), INT), int_min()),
        relation("<", arithmetic("*", int(46341), int(46341), INT), int(0)),
        equal(negated(int_min(), INT), int_min()),
        equal(absolute(int_min()), int_min()),
        equal(absolute(int(-5)), int(5)),
        equal(arithmetic("/", int(-7), int(2), INT), int(-3)),
        equal(arithmetic("%", int(-7), int(2), INT), int(-1)),
        equal(arithmetic("/", int(7), int(-2), INT), int(-3)),
        equal(arithmetic("%", int(7), int(-2), INT), int(1)),
        equal(arithmetic("%", int(-7), int(-2), INT), int(-1)),
        equal(arithmetic("/", int_min(), int(-1), INT), int_min()),
        equal(arithmetic("%", int_min(), int(-1), INT), int(0)),
        equal(arithmetic("&", int(5), int(3), INT), int(1)),
        equal(arithmetic("|", int(5), int(3), INT), int(7)),
        equal(arithmetic("^", int(5), int(3), INT), int(6)),
        equal(complement(int(5)), int(-6)),
    ];
    for claim in &claims {
        assert_eq!(holds(claim), Verdict::True, "{claim:?}");
    }
}

#[test]
fn shift_counts_are_taken_modulo_the_width() {
    let cases = [
        ("<<", int(1), int(32), int(1)),
        ("<<", int(1), int(31), int_min()),
        ("<<", int(1), int(33), int(2)),
        ("<<", int(1), int(-1), int_min()),
        (">>>", int(-1), int(28), int(15)),
        (">>>", int(-1), int(32), int(-1)),
        (">>", int(-16), int(2), int(-4)),
        (">>", int(-16), int(34), int(-4)),
        (">>>", int(-1), int(31), int(1)),
    ];
    for (operator, value, count, expected) in cases {
        let claim = equal(arithmetic(operator, value, count, INT), expected);
        assert_eq!(holds(&claim), Verdict::True, "{claim:?}");
    }
}

#[test]
fn long_arithmetic_wraps_at_64_bits() {
    let claims = [
        equal(
            arithmetic("+", long("9223372036854775807"), long("1"), LONG),
            long_min(),
        ),
        equal(
            arithmetic("-", long_min(), long("1"), LONG),
            long("9223372036854775807"),
        ),
        relation(
            "<",
            arithmetic("*", long("3037000500"), long("3037000500"), LONG),
            long("0"),
        ),
        equal(arithmetic("+", int(2_147_483_647), long("1"), LONG), long("2147483648")),
        equal(arithmetic("/", long("-7"), long("2"), LONG), long("-3")),
        equal(arithmetic("<<", long("1"), int(64), LONG), long("1")),
        equal(arithmetic("<<", long("1"), int(63), LONG), long_min()),
        equal(arithmetic(">>>", long("-1"), long("60"), LONG), long("15")),
        equal(arithmetic("<<", int(1), long("33"), INT), int(2)),
    ];
    for claim in &claims {
        assert_eq!(holds(claim), Verdict::True, "{claim:?}");
    }
}

#[test]
fn casts_wrap_and_narrow_types_keep_their_range() {
    let (byte, short, char) = ((8, true), (16, true), (16, false));
    let claims = [
        equal(cast(int(200), byte), int(-56)),
        equal(cast(int(40000), short), int(-25536)),
        equal(cast(int(-1), char), int(65535)),
        equal(cast(long("3000000000"), INT), int(-1_294_967_296)),
        equal(cast(int(-1), LONG), long("-1")),
        equal(
            arithmetic("+", cast(int(128), byte), cast(int(128), byte), INT),
            int(-256),
        ),
        relation(">=", variable("c", char), int(0)),
        relation("<=", variable("c", char), int(65535)),
        relation("<=", variable("b", byte), int(127)),
    ];
    for claim in &claims {
        assert_eq!(holds(claim), Verdict::True, "{claim:?}");
    }
    assert_eq!(holds(&relation(">=", variable("s", short), int(0))), Verdict::Open);
    let byte_value = variable("b", byte);
    let claim = relation(">", arithmetic("+", byte_value.clone(), int(1), INT), int(0));
    assert_eq!(
        decide(&[equal(byte_value, int(127))], &claim, Options::default()),
        Verdict::True
    );
    assert_eq!(holds(&claim), Verdict::Open);
}

#[test]
fn guarded_arithmetic_is_decided_only_when_it_cannot_overflow() {
    let n = variable("n", INT);
    let guard = logical(
        Some("&&"),
        vec![relation(">", n.clone(), int(0)), relation("<", n.clone(), int(100))],
    );
    let positive = relation(">", arithmetic("+", n.clone(), int(1), INT), int(0));
    assert_eq!(decide(&[guard], &positive, Options::default()), Verdict::True);
    assert_eq!(
        decide(&[relation(">", n, int(0))], &positive, Options::default()),
        Verdict::Open
    );
    let big = variable("big", LONG);
    let range = logical(
        Some("&&"),
        vec![
            relation(">", big.clone(), long("0")),
            relation("<", big.clone(), long("1000000")),
        ],
    );
    let query = relation("<", arithmetic("*", big.clone(), big, LONG), long("1000000000000"));
    assert_eq!(decide(&[range], &query, Options::default()), Verdict::True);
    let remainder = arithmetic("%", variable("x", INT), int(2), INT);
    let never_two = logical(
        Some("||"),
        vec![
            equal(remainder.clone(), int(2)),
            relation("<", remainder.clone(), int(2)),
        ],
    );
    assert_eq!(holds(&never_two), Verdict::True);
    assert_eq!(holds(&not(equal(remainder, int(2)))), Verdict::True);
}

#[test]
fn zero_divisors_follow_the_bit_vector_rules_unless_ruled_out() {
    let x = variable("x", INT);
    let by_zero = arithmetic("/", x.clone(), int(0), INT);
    let minus_one = logical(
        Some("||"),
        vec![relation("<", x.clone(), int(0)), equal(by_zero, int(-1))],
    );
    assert_eq!(holds(&minus_one), Verdict::True);
    assert_eq!(
        holds(&equal(arithmetic("%", x.clone(), int(0), INT), x.clone())),
        Verdict::True
    );
    let unknown = arithmetic("/", int(7), variable("d", INT), INT);
    let options = Options {
        non_zero_divisors: true,
        ..Options::default()
    };
    assert_eq!(
        decide(&[], &equal(unknown.clone(), int(-1)), Options::default()),
        Verdict::Open
    );
    let zero = [equal(variable("d", INT), int(0))];
    assert_eq!(
        decide(&zero, &equal(unknown.clone(), int(-1)), Options::default()),
        Verdict::True
    );
    assert_eq!(decide(&zero, &equal(unknown, int(-1)), options), Verdict::Unreachable);
}

#[test]
fn a_leaf_read_at_two_widths_is_left_open() {
    let narrow = relation(">", variable("n", INT), int(5));
    let wide = relation(">", variable("n", LONG), long("3"));
    assert_eq!(decide(&[narrow], &wide, Options::default()), Verdict::Open);
}

const UNSIGNED: (u32, bool) = (32, false);
const BYTE: (u32, bool) = (8, true);

#[test]
fn an_operation_read_again_has_the_same_result() {
    for width in [BYTE, INT, LONG, UNSIGNED] {
        for operator in ["%", "/", "<<", ">>", "*", "&"] {
            let result = || arithmetic(operator, variable("n", width), variable("m", width), width);
            let above = |term: Term, limit: &str| relation(">", term, constant(limit, width));
            assert_eq!(
                decide(&[above(result(), "5")], &above(result(), "3"), Options::default()),
                Verdict::True,
                "{operator} {width:?}"
            );
            let beyond = || relation(">", result(), variable("x", width));
            assert_eq!(
                decide(&[beyond()], &beyond(), Options::default()),
                Verdict::True,
                "{operator} {width:?}"
            );
            assert_eq!(
                decide(&[above(result(), "3")], &above(result(), "5"), Options::default()),
                Verdict::Open,
                "{operator} {width:?}"
            );
        }
        let turned = |one: &str, other: &str| arithmetic("*", variable(one, width), variable(other, width), width);
        assert_eq!(holds(&equal(turned("n", "m"), turned("m", "n"))), Verdict::True);
        let scaled = || arithmetic("/", turned("n", "m"), constant("100", width), width);
        assert_eq!(holds(&equal(scaled(), scaled())), Verdict::True);
    }
}

#[test]
fn equal_operands_give_equal_results() {
    let known = || [equal(variable("n", INT), variable("k", INT))];
    for operator in ["%", "/", "<<", ">>", ">>>", "*", "^"] {
        let result = |name: &str| arithmetic(operator, variable(name, INT), variable("m", INT), INT);
        assert_eq!(
            decide(&known(), &equal(result("n"), result("k")), Options::default()),
            Verdict::True,
            "{operator}"
        );
        assert_eq!(holds(&equal(result("n"), result("k"))), Verdict::Open, "{operator}");
    }
    let plain = |name: &str| {
        let whole = |name: &str| {
            let mut term = Term::new("name", Some(name), Vec::new());
            term.integer = true;
            term
        };
        relation("*", whole(name), whole("m"))
    };
    let whole = |name: &str| plain(name).children[0].clone();
    assert_eq!(
        decide(
            &[equal(whole("n"), whole("k"))],
            &equal(plain("n"), plain("k")),
            Options::default()
        ),
        Verdict::True
    );
}

#[test]
fn a_call_that_may_change_its_result_is_divided_afresh() {
    let next = || {
        sized(
            Term::new("call", None, vec![Term::new("name", Some("next"), Vec::new())]),
            INT,
        )
    };
    let divides = || equal(arithmetic("%", next(), variable("k", INT), INT), int(0));
    assert_eq!(decide(&[divides()], &divides(), Options::default()), Verdict::Open);
    assert_eq!(
        decide(
            &[divides()],
            &divides(),
            Options {
                same_calls: true,
                ..Options::default()
            }
        ),
        Verdict::True
    );
}
