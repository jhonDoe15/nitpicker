use super::shown::real;
use crate::solver::numbers::Rational;
use crate::solver::{counterexample, Options};
use crate::typescript::rules::logic_terms::Term;
use num_bigint::BigInt;

fn leaf(kind: &'static str, value: &str) -> Term {
    Term::new(kind, Some(value), Vec::new())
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
    Options { integers: true, ..Options::default() }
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
    assert_eq!(counterexample(&conditions, &binary(">", name("x"), leaf("literal", "3")), whole_numbers()), None);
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
            assert!(counterexample(&[], claim, Options::default()).is_some(), "signed {signed}");
        }
        let conditions = [binary("===", common, octet_literal("5", signed))];
        let claim = binary("===", a, octet_literal("1", signed));
        assert!(counterexample(&conditions, &claim, Options::default()).is_some(), "signed {signed}");
    }
}

#[test]
fn yes_no_names_are_shown_and_their_unread_numbers_are_not() {
    let either = Term::new("logical", Some("||"), vec![name("a"), name("b")]);
    let found = counterexample(&[], &either, Options::default());
    assert_eq!(found.as_deref(), Some("name:\"a\" = false, name:\"b\" = false"));
}

#[test]
fn literals_and_not_a_number_flags_stay_hidden() {
    let found =
        counterexample(&[], &binary("===", name("s"), leaf("literal", "\"a\"")), Options::default()).expect("refuted");
    assert!(found.is_empty() || found.starts_with("name:\"s\" = "), "{found}");
    assert!(!found.contains(", "), "{found}");
}

#[test]
fn a_fixed_width_value_is_shown_in_its_own_sign() {
    let int = sized(name("x"), 32, true);
    let grows = binary(">", sized(binary("+", int.clone(), sized(leaf("literal", "1"), 32, true)), 32, true), int);
    assert_eq!(counterexample(&[], &grows, Options::default()).as_deref(), Some("name:\"x\" = 2147483647"));
    let unsigned = sized(name("u"), 32, false);
    let below = binary("!==", unsigned, sized(leaf("literal", "4294967295"), 32, false));
    assert_eq!(counterexample(&[], &below, Options::default()).as_deref(), Some("name:\"u\" = 4294967295"));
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
    let masked = sized(binary("&", word("b", true), sized(leaf("literal", "0"), 16, true)), 16, true);
    let conditions = [binary("===", masked, word("n", true))];
    let query = binary("!==", word("b", false), sized(leaf("literal", "65535"), 16, false));
    let found = counterexample(&conditions, &query, Options::default());
    assert_eq!(found.as_deref(), Some("name:\"b\" = 65535, name:\"n\" = 0"));
}
