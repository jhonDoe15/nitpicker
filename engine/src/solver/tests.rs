//! Hand-written questions, one for each thing the solver has to know.
use super::asked::Asked;
use super::facts::solve_facts;
use super::theory::Outcome;
use super::work::{WORK_LIMIT, Work};
use super::{Counterexample, Options, Verdict, by_sums, counterexample, decide, proves, question};
use crate::typescript::rules::logic_terms::{Term, ValueModel, logical, not};

fn name(value: &str) -> Term {
    Term::new("name", Some(value), Vec::new())
}

fn number(value: &str) -> Term {
    Term::new("literal", Some(value), Vec::new())
}

fn binary(operator: &str, left: Term, right: Term) -> Term {
    Term::new("binary", Some(operator), vec![left, right])
}

fn size(owner: &str) -> Term {
    let mut term = Term::new("member", Some("length"), vec![name(owner)]);
    term.model = Some(ValueModel::Size);
    term
}

fn whole(value: &str) -> Term {
    let mut term = name(value);
    term.integer = true;
    term
}

fn asked(conditions: &[Term], query: &Term) -> Verdict {
    decide(conditions, query, Options::default())
}

#[test]
fn a_bound_decides_a_weaker_bound_and_refutes_a_contrary_one() {
    let known = [binary(">", name("n"), number("5"))];
    assert_eq!(asked(&known, &binary(">", name("n"), number("3"))), Verdict::True);
    assert_eq!(asked(&known, &binary("<=", name("n"), number("5"))), Verdict::False);
    assert_eq!(asked(&known, &binary(">", name("n"), number("7"))), Verdict::Open);
}

#[test]
fn a_proof_holds_exactly_where_no_values_can_refute_the_query() {
    let known = [binary(">", name("n"), number("5"))];
    for limit in ["3", "7"] {
        let query = binary(">", name("n"), number(limit));
        let found = counterexample(&known, &query, Options::default());
        assert_eq!(
            proves(&known, &query, Options::default()),
            found == Counterexample::Impossible
        );
    }
    assert!(proves(&known, &binary(">", name("n"), number("3")), Options::default()));
    assert!(!proves(
        &known,
        &binary(">", name("n"), number("7")),
        Options::default()
    ));
}

#[test]
fn a_failed_comparison_may_be_not_a_number() {
    let known = [not(binary(">", name("n"), number("5")))];
    assert_eq!(asked(&known, &binary("<=", name("n"), number("5"))), Verdict::Open);
    assert_eq!(asked(&known, &binary(">", name("n"), number("7"))), Verdict::False);
}

#[test]
fn a_size_is_a_whole_number_that_is_never_negative() {
    assert_eq!(asked(&[], &binary(">=", size("items"), number("0"))), Verdict::True);
    let not_empty = [not(binary("===", size("items"), number("0")))];
    assert_eq!(
        asked(&not_empty, &binary("<", size("items"), number("1"))),
        Verdict::False
    );
    let between = [
        binary(">", size("items"), number("0")),
        binary("<", size("items"), number("1")),
    ];
    assert_eq!(asked(&between, &name("p")), Verdict::Unreachable);
    assert_eq!(
        asked(
            &[binary(">", name("x"), number("0"))],
            &binary("<", name("x"), number("1"))
        ),
        Verdict::Open
    );
}

#[test]
fn two_sizes_that_differ_are_at_least_one_apart() {
    let shorter = [binary("<", size("items"), size("rows"))];
    let next = binary("+", size("items"), number("1"));
    assert_eq!(
        asked(&shorter, &binary("<=", next.clone(), size("rows"))),
        Verdict::True
    );
    assert_eq!(
        asked(&shorter, &binary("<", size("rows"), next.clone())),
        Verdict::False
    );
    let squeezed = [shorter[0].clone(), binary("<", size("rows"), next)];
    assert_eq!(asked(&squeezed, &name("p")), Verdict::Unreachable);
}

#[test]
fn whole_number_mode_reads_a_whole_decimal_and_refuses_a_fraction() {
    let whole_numbers = Options {
        integers: true,
        ..Options::default()
    };
    let known = [binary(">", name("n"), number("1.0"))];
    assert_eq!(
        decide(&known, &binary(">=", name("n"), number("2")), whole_numbers),
        Verdict::True
    );
    let halves = [binary(">", name("n"), number("1.5"))];
    assert_eq!(
        decide(&halves, &binary(">=", name("n"), number("2")), whole_numbers),
        Verdict::Open
    );
}

#[test]
fn whole_number_equalities_are_solved_exactly() {
    let twice = |operand: Term| binary("*", number("2"), operand);
    let odd = [binary(
        "===",
        twice(whole("i")),
        binary("+", twice(whole("j")), number("1")),
    )];
    assert_eq!(asked(&odd, &name("p")), Verdict::Unreachable);
    let even = [binary(
        "===",
        twice(whole("i")),
        binary("+", twice(whole("j")), number("2")),
    )];
    assert_eq!(asked(&even, &binary(">", whole("i"), whole("j"))), Verdict::True);
}

#[test]
fn literals_with_different_text_are_different_values() {
    let text = |value: &str| number(&format!("\"{value}\""));
    let known = [binary("===", name("kind"), text("a"))];
    assert_eq!(asked(&known, &binary("===", name("kind"), text("b"))), Verdict::False);
    assert_eq!(
        asked(&known, &binary("!==", name("kind"), number("null"))),
        Verdict::True
    );
}

#[test]
fn the_sign_of_a_product_follows_the_signs_of_its_factors() {
    let product = binary("*", size("rows"), size("columns"));
    assert_eq!(asked(&[], &binary(">=", product.clone(), number("0"))), Verdict::True);
    let filled = [
        binary(">", size("rows"), number("1")),
        binary(">", size("columns"), number("2")),
    ];
    assert_eq!(
        asked(&filled, &binary(">=", product.clone(), number("6"))),
        Verdict::True
    );
    assert_eq!(asked(&filled, &binary(">=", product, number("7"))), Verdict::Open);
}

#[test]
fn a_choice_between_whole_numbers_is_followed_both_ways() {
    let chosen = Term::new(
        "conditional",
        None,
        vec![name("p"), size("left"), binary("+", size("right"), number("1"))],
    );
    assert_eq!(asked(&[], &binary(">=", chosen.clone(), number("0"))), Verdict::True);
    assert_eq!(
        asked(&[not(name("p"))], &binary(">", chosen, number("0"))),
        Verdict::True
    );
}

#[test]
fn a_fraction_among_whole_numbers_leaves_the_question_open() {
    let options = Options {
        integers: true,
        ..Options::default()
    };
    let query = binary(">", name("n"), number("0.5"));
    assert_eq!(
        decide(&[binary(">", name("n"), number("1"))], &query, options),
        Verdict::Open
    );
}

#[test]
fn the_same_call_is_another_value_unless_calls_are_trusted() {
    let call = || Term::new("call", None, vec![name("read")]);
    let known = [binary(">", call(), number("5"))];
    let query = binary(">", call(), number("3"));
    assert_eq!(asked(&known, &query), Verdict::Open);
    assert_eq!(
        decide(
            &known,
            &query,
            Options {
                same_calls: true,
                ..Options::default()
            }
        ),
        Verdict::True
    );
}

#[test]
fn the_truth_table_answers_before_any_number_is_read() {
    let both = logical(Some("&&"), vec![name("a"), name("b")]);
    assert_eq!(solve_facts(&[both], &name("a")), Verdict::True);
    assert_eq!(solve_facts(&[not(name("a"))], &name("a")), Verdict::False);
    assert_eq!(solve_facts(&[name("a")], &name("b")), Verdict::Open);
    let known = [binary(">", name("n"), number("5"))];
    assert_eq!(solve_facts(&known, &binary(">", name("n"), number("3"))), Verdict::True);
    assert_eq!(solve_facts(&known, &binary(">", name("m"), number("3"))), Verdict::Open);
}

#[test]
fn spent_questions_are_open_and_a_repeated_one_costs_nothing() {
    let above = |bound: &str| binary(">", name("n"), number(bound));
    let mut asked = Asked::allowing(1);
    assert_eq!(asked.solve(&[above("5")], &above("3")), Verdict::True);
    assert_eq!(asked.solve(&[above("5")], &above("4")), Verdict::Open);
    assert_eq!(asked.solve(&[above("5")], &above("3")), Verdict::True);
    assert_eq!(asked.solve(&[name("a")], &name("a")), Verdict::True);
}

fn counted(tests: impl Iterator<Item = Term>) -> Term {
    let choices = tests.map(|test| Term::new("conditional", None, vec![test, number("1"), number("0")]));
    choices
        .reduce(|sum, next| binary("+", sum, next))
        .expect("one test at least")
}

#[test]
fn many_choices_in_one_comparison_are_named_instead_of_read_every_way() {
    for count in [8, 9, 12] {
        let total = counted((0..count).map(|index| name(&format!("p{index}"))));
        assert_eq!(
            asked(&[], &binary("<=", total.clone(), number(&count.to_string()))),
            Verdict::True,
            "{count} choices"
        );
        assert_eq!(
            asked(&[], &binary(">", total.clone(), number(&count.to_string()))),
            Verdict::False,
            "{count} choices"
        );
        assert_eq!(
            asked(&[], &binary("<", total, number("3"))),
            Verdict::Open,
            "{count} choices"
        );
    }
    let compared = counted((0..10).map(|index| binary("<", name(&format!("x{index}")), name(&format!("y{index}")))));
    let all_below: Vec<Term> = (0..10)
        .map(|index| binary("<", name(&format!("x{index}")), name(&format!("y{index}"))))
        .collect();
    assert_eq!(
        asked(&all_below, &binary("===", compared.clone(), number("10"))),
        Verdict::True
    );
    assert_eq!(asked(&[], &binary("<=", compared, number("10"))), Verdict::True);
}

#[test]
fn arithmetic_on_literals_is_the_number_it_makes() {
    let sum = |left: &str, right: &str| binary("+", number(left), number(right));
    let above = [binary(">", name("a"), sum("1.5", "2"))];
    assert_eq!(asked(&above, &binary(">", name("a"), number("3.5"))), Verdict::True);
    let not_above = [
        not(binary(">", name("a"), sum("0.1", "0.2"))),
        binary("===", name("a"), name("a")),
    ];
    assert_eq!(
        asked(&not_above, &binary("<=", name("a"), sum("0.1", "0.2"))),
        Verdict::True
    );
    let rounded = [binary("===", name("a"), sum("0.1", "0.2"))];
    assert_eq!(asked(&rounded, &binary("===", name("a"), number("0.3"))), Verdict::Open);
    let negative = [binary(
        "<",
        name("a"),
        Term::new("unary", Some("-"), vec![number("1.5")]),
    )];
    assert_eq!(asked(&negative, &binary("<", name("a"), number("0"))), Verdict::True);
    let nothing = [
        not(binary(">", name("a"), binary("/", number("0"), number("0")))),
        binary("===", name("a"), name("a")),
    ];
    assert_eq!(
        asked(
            &nothing,
            &binary("<=", name("a"), binary("/", number("0"), number("0")))
        ),
        Verdict::Open
    );
}

#[test]
fn two_spellings_of_one_number_are_the_same_value() {
    let known = [binary("===", name("a"), number("1.5"))];
    assert_eq!(asked(&known, &binary("===", name("a"), number("1.50"))), Verdict::True);
}

#[test]
fn products_of_products_are_settled() {
    let nested = |factor: fn(&str) -> Term| {
        let pair = |left: &str, right: &str| binary("*", factor(left), factor(right));
        binary("*", pair("a", "b"), pair("c", "d"))
    };
    let one = [binary("===", nested(size), number("1"))];
    assert_eq!(asked(&one, &binary("===", size("a"), number("1"))), Verdict::True);
    let above_one = ["a", "b", "c", "d"].map(|name| binary(">", whole(name), number("1")));
    assert_eq!(
        asked(&above_one, &binary(">", nested(whole), whole("a"))),
        Verdict::True
    );
}

#[test]
fn a_search_ends_without_an_answer_when_its_work_is_spent() {
    let text = |index: usize| number(&format!("\"k{index}\""));
    let known = [binary("===", name("s"), number("\"other\""))];
    let any = (0..40).map(|index| binary("===", name("s"), text(index)));
    let any = any
        .reduce(|left, right| logical(Some("||"), vec![left, right]))
        .expect("operands");
    let outcome = |limit: u64| {
        let (encoding, facts, asked) =
            question(&known, &any, Options::default(), &Work::new(WORK_LIMIT)).expect("encodes");
        by_sums(&encoding, &facts, &asked, true, &Work::new(limit)).map_or(Outcome::Unknown, |(outcome, _)| outcome)
    };
    assert_eq!(outcome(WORK_LIMIT), Outcome::Unsatisfiable);
    let spent: Vec<u64> = (1..=60)
        .map(|step| step * 50_000)
        .filter(|limit| outcome(*limit) != Outcome::Unsatisfiable)
        .collect();
    assert!(spent.len() > 10 && spent.len() < 60, "{spent:?}");
    assert!(
        spent.iter().all(|limit| outcome(*limit) == Outcome::Unknown),
        "{spent:?}"
    );
}
