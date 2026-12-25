use super::shown::real;
use crate::solver::model::sampled;
use crate::solver::numbers::Rational;
use crate::solver::theory::Outcome;
use crate::solver::{self, Counterexample, Options, WORK_LIMIT, Work, by_sums, question};
use crate::typescript::rules::logic_terms::Term;
use num_bigint::BigInt;

fn leaf(kind: &'static str, value: &str) -> Term {
    Term::new(kind, Some(value), Vec::new())
}

fn counterexample(conditions: &[Term], query: &Term, options: Options) -> Option<String> {
    match solver::counterexample(conditions, query, options) {
        Counterexample::Found(values) => Some(values),
        Counterexample::Impossible | Counterexample::Unsettled => None,
    }
}

fn name(value: &str) -> Term {
    leaf("name", value)
}

fn sized(mut term: Term, bits: u32, signed: bool) -> Term {
    term.bits = Some(bits);
    term.signed = signed;
    term
}

fn binary(operator: &str, left: Term, right: Term) -> Term {
    Term::new("binary", Some(operator), vec![left, right])
}

fn whole_numbers() -> Options {
    Options {
        integers: true,
        ..Options::default()
    }
}

#[test]
fn a_refuted_bound_is_explained_by_a_value_that_breaks_it() {
    let found =
        counterexample(&[], &binary(">", name("count"), leaf("literal", "20")), whole_numbers()).expect("refuted");
    let value = found.strip_prefix("name:\"count\" = ").expect("names count");
    assert!(value.parse::<i64>().expect("whole number") <= 20, "{found}");
}

#[test]
fn a_claim_the_conditions_settle_has_no_counterexample() {
    let conditions = [binary(">", name("x"), leaf("literal", "5"))];
    let claim = binary(">", name("x"), leaf("literal", "3"));
    assert_eq!(
        solver::counterexample(&conditions, &claim, whole_numbers()),
        Counterexample::Impossible
    );
}

fn octet(value: &str, signed: bool) -> Term {
    sized(name(value), 8, signed)
}

fn octet_literal(value: &str, signed: bool) -> Term {
    sized(leaf("literal", value), 8, signed)
}

#[test]
fn small_fixed_width_bitwise_and_product_claims_are_refuted() {
    for signed in [true, false] {
        let (a, b) = (octet("a8", signed), octet("b8", signed));
        let common = sized(binary("&", a.clone(), b.clone()), 8, signed);
        let times = sized(binary("*", a.clone(), b), 8, signed);
        let claims = [
            binary("!==", common.clone(), octet_literal("5", signed)),
            binary("!==", times, octet_literal("3", signed)),
        ];
        for claim in &claims {
            assert!(
                counterexample(&[], claim, Options::default()).is_some(),
                "signed {signed}"
            );
        }
        let conditions = [binary("===", common, octet_literal("5", signed))];
        let claim = binary("===", a, octet_literal("1", signed));
        assert!(
            counterexample(&conditions, &claim, Options::default()).is_some(),
            "signed {signed}"
        );
    }
}

#[test]
fn yes_no_names_are_shown_and_their_unread_numbers_are_not() {
    let either = Term::new("logical", Some("||"), vec![name("a"), name("b")]);
    let found = counterexample(&[], &either, Options::default());
    assert_eq!(found.as_deref(), Some("name:\"a\" = false, name:\"b\" = false"));
}

#[test]
fn a_number_that_only_fails_the_claim_as_not_a_number_is_shown_as_such() {
    let above = binary(">", name("a"), leaf("literal", "10"));
    let not_at_most = Term::new("unary", Some("!"), vec![binary("<=", name("a"), leaf("literal", "10"))]);
    let found = counterexample(&[not_at_most], &above, Options::default());
    assert_eq!(found.as_deref(), Some("name:\"a\" = NaN"));
}

#[test]
fn a_not_a_number_value_is_shown_once_when_its_truth_is_read_too() {
    let itself = binary("===", name("a"), name("a"));
    let either = Term::new("logical", Some("||"), vec![name("a"), itself]);
    let found = counterexample(&[], &either, Options::default());
    assert_eq!(found.as_deref(), Some("name:\"a\" = NaN"));
}

#[test]
fn literals_and_not_a_number_flags_stay_hidden() {
    let found = counterexample(
        &[],
        &binary("===", name("s"), leaf("literal", "\"a\"")),
        Options::default(),
    )
    .expect("refuted");
    assert!(found.is_empty() || found.starts_with("name:\"s\" = "), "{found}");
    assert!(!found.contains(", "), "{found}");
}

#[test]
fn a_fixed_width_value_is_shown_in_its_own_sign() {
    let int = sized(name("x"), 32, true);
    let grows = binary(
        ">",
        sized(
            binary("+", int.clone(), sized(leaf("literal", "1"), 32, true)),
            32,
            true,
        ),
        int,
    );
    assert_eq!(
        counterexample(&[], &grows, Options::default()).as_deref(),
        Some("name:\"x\" = 2147483647")
    );
    let unsigned = sized(name("u"), 32, false);
    let below = binary("!==", unsigned, sized(leaf("literal", "4294967295"), 32, false));
    assert_eq!(
        counterexample(&[], &below, Options::default()).as_deref(),
        Some("name:\"u\" = 4294967295")
    );
}

#[test]
fn real_numbers_print_as_the_javascript_solver_prints_them() {
    let ratio = |top: i64, bottom: i64| Rational::new(BigInt::from(top), BigInt::from(bottom));
    assert_eq!(real(&ratio(2, 1)), "2.0");
    assert_eq!(real(&ratio(-1, 1)), "-1.0");
    assert_eq!(real(&ratio(3, 2)), "(/ 3.0 2.0)");
    assert_eq!(real(&ratio(-3, 2)), "(- (/ 3.0 2.0))");
}

#[test]
fn a_leaf_read_again_through_an_earlier_wrap_is_still_shown() {
    let word = |name_of: &str, signed: bool| sized(name(name_of), 16, signed);
    let masked = sized(
        binary("&", word("b", true), sized(leaf("literal", "0"), 16, true)),
        16,
        true,
    );
    let conditions = [binary("===", masked, word("n", true))];
    let query = binary("!==", word("b", false), sized(leaf("literal", "65535"), 16, false));
    let found = counterexample(&conditions, &query, Options::default());
    assert_eq!(found.as_deref(), Some("name:\"b\" = 65535, name:\"n\" = 0"));
}

#[test]
fn a_claim_the_search_gives_up_on_is_refuted_by_trying_numbers() {
    let long = |name_of: &str| sized(name(name_of), 64, true);
    let number = |value: &str| sized(leaf("literal", value), 64, true);
    let both = |operator: &str, left: Term, right: Term| sized(binary(operator, left, right), 64, true);
    let left = both(
        "|",
        both("&", long("a"), number("100")),
        both(">>", number("100"), number("-1")),
    );
    let right = both("&", both("|", long("b"), long("a")), number("128"));
    let claim = binary("===", left, right);
    let work = Work::new(WORK_LIMIT);
    let (encoding, facts, asked) = question(&[], &claim, Options::default(), &work).ok().expect("encodes");
    let (outcome, _) = by_sums(&encoding, &facts, &asked, false, &work).ok().expect("lowers");
    assert!(
        outcome == Outcome::Unknown,
        "the search now answers this itself: pick a question it gives up on"
    );
    assert!(sampled(outcome, &encoding, &facts, &asked).is_some());
    let found = counterexample(&[], &claim, Options::default()).expect("refuted");
    assert!(
        found.contains("name:\"a\" = ") && found.contains("name:\"b\" = "),
        "{found}"
    );
    assert_eq!(counterexample(&[], &claim, Options::default()), Some(found));
}

#[test]
fn a_number_the_claim_leaves_free_is_shown_as_a_small_one() {
    let long = |term: Term| sized(term, 64, true);
    let size = long(name("size"));
    let conditions = [
        binary(">=", size.clone(), long(leaf("literal", "0"))),
        binary("<=", size.clone(), long(leaf("literal", "281474976710656"))),
    ];
    let int = |term: Term| sized(term, 32, true);
    let cut = int(Term::new("cast", None, vec![size]));
    let difference = int(binary("-", cut.clone(), int(name("a"))));
    let positive = binary(">", difference, int(leaf("literal", "0")));
    let above = binary(">", cut, int(name("a")));
    let not = |term: &Term| Term::new("unary", Some("!"), vec![term.clone()]);
    let both = |left: Term, right: Term| Term::new("logical", Some("&&"), vec![left, right]);
    let neither = both(not(&positive), not(&above));
    let claim = Term::new("logical", Some("||"), vec![both(positive, above), neither]);
    let found = counterexample(&conditions, &claim, Options::default());
    assert_eq!(found.as_deref(), Some("name:\"a\" = -2147483648, name:\"size\" = 0"));
}

#[test]
fn a_name_read_signed_and_then_unsigned_is_tried_with_negative_numbers() {
    let conditions = [binary("<", octet("x", true), octet_literal("-100", true))];
    let claim = binary("<", octet("x", false), octet_literal("100", false));
    let (encoding, facts, asked) = question(&conditions, &claim, Options::default(), &Work::new(WORK_LIMIT))
        .ok()
        .expect("encodes");
    assert!(sampled(Outcome::Unknown, &encoding, &facts, &asked).is_some());
    assert!(sampled(Outcome::Unsatisfiable, &encoding, &facts, &asked).is_none());
}
