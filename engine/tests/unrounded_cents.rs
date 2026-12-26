//! What `unrounded-cents` reports and leaves alone. `« »` in a case marks the expression it reports; a case without
//! marks is silent.
use std::fmt::Write as _;

mod marked_cases;

const COMMAND: &str = "unrounded-cents";

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            let text = include_str!(concat!("unrounded_cents/", $file, ".txt"));
            marked_cases::assert_cases(COMMAND, stringify!($name), text);
        }
    };
}

cases!(a_price_cut_off_to_whole_cents_is_reported, "reported/cut");
cases!(
    an_amount_that_a_payment_service_gets_unrounded_is_reported,
    "reported/payments"
);
cases!(every_amount_of_every_known_service_is_reported, "reported/services");
cases!(cents_that_are_kept_or_compared_unrounded_are_reported, "reported/kept");

cases!(a_product_that_is_rounded_is_silent, "silent/rounded");
cases!(a_price_known_to_be_whole_is_silent, "silent/whole");
cases!(a_whole_number_is_known_by_where_it_comes_from, "silent/whole-sources");
cases!(a_percentage_is_silent, "silent/percent");
cases!(a_number_that_is_no_price_in_cents_is_silent, "silent/other-numbers");
cases!(an_amount_that_need_not_be_whole_cents_is_silent, "silent/services");

cases!(
    right_and_wrong_amounts_of_a_shop_server_are_told_apart,
    "mixed/shop-server"
);
cases!(right_and_wrong_amounts_of_a_next_shop_are_told_apart, "mixed/next-shop");
cases!(shapes_found_by_review_are_told_apart, "mixed/from-review");
cases!(more_shapes_found_by_review_are_told_apart, "mixed/from-review-2");
cases!(shapes_found_by_a_third_review_are_told_apart, "mixed/from-review-3");

fn said(group: &str, code: &str) -> String {
    let stripe = "import Stripe from 'stripe';\nconst stripe = new Stripe(process.env.STRIPE_SECRET_KEY!);\n";
    let text =
        format!("{stripe}export const pay = (order: {{ total: number }}, paid: Stripe.PaymentIntent) => {code};\n");
    marked_cases::message(COMMAND, group, "src/pay.ts", &text)
}

const ROUND: &str = "Round it: `Math.round(order.total * 100)`.";

#[test]
fn a_cut_says_that_some_prices_lose_a_cent() {
    let expected = format!(
        "`Math.floor(order.total * 100)` makes some prices one cent lower: `19.99 * 100` is `1998.9999999999998`, \
         which becomes 1998. {ROUND}"
    );
    assert_eq!(said("floor", "Math.floor(order.total * 100)"), expected);
}

#[test]
fn rounding_up_says_that_some_prices_gain_a_cent() {
    let expected = format!(
        "`Math.ceil(order.total * 100)` makes some prices one cent higher: `1.1 * 100` is `110.00000000000001`, \
         which becomes 111. {ROUND}"
    );
    assert_eq!(said("ceil", "Math.ceil(order.total * 100)"), expected);
}

#[test]
fn an_unrounded_amount_names_the_service_that_refuses_it() {
    let expected = format!(
        "`order.total * 100` is not always a whole number: `19.99 * 100` is `1998.9999999999998`, and Stripe takes \
         whole numbers only, so it refuses some prices. {ROUND}"
    );
    let code = "stripe.paymentIntents.create({ amount: order.total * 100, currency: 'usd' })";
    assert_eq!(said("sent", code), expected);
}

#[test]
fn cents_that_are_kept_are_explained_without_a_service() {
    let expected = format!(
        "`order.total * 100` is not always a whole number of cents: `19.99 * 100` is `1998.9999999999998`. {ROUND}"
    );
    assert_eq!(said("kept", "({ totalCents: order.total * 100 })"), expected);
}

#[test]
fn a_big_int_says_that_it_throws() {
    let expected = "`BigInt(order.total * 100)` throws for some prices: `19.99 * 100` is `1998.9999999999998`, and \
                    BigInt takes whole numbers only. Round it: `BigInt(Math.round(order.total * 100))`.";
    assert_eq!(said("big", "BigInt(order.total * 100)"), expected);
}

#[test]
fn a_comparison_says_that_some_prices_never_match() {
    let expected = format!(
        "`order.total * 100` never equals the paid amount for some prices: `19.99 * 100` is `1998.9999999999998`. \
         {ROUND}"
    );
    assert_eq!(said("compared", "paid.amount_received === order.total * 100"), expected);
}

/// The part of a message that shows what to write instead.
fn fix(group: &str, code: &str) -> String {
    let text = said(group, code);
    text.split_once("Round it: ").expect("a fix").1.to_string()
}

#[test]
fn every_way_to_cut_is_answered_with_the_rounded_product() {
    let rounded = "`Math.round(order.total * 100)`.";
    let cuts = [
        "Math.trunc(order.total * 100)",
        "parseInt(order.total * 100)",
        "parseInt((order.total * 100).toString(), 10)",
        "~~(order.total * 100)",
        "(order.total * 100) | 0",
    ];
    for (index, cut) in cuts.into_iter().enumerate() {
        assert_eq!(fix(&format!("fix-{index}"), cut), rounded, "{cut}");
    }
}

#[test]
fn a_cut_of_a_variable_is_answered_with_the_variable() {
    let code = "{ const raw = order.total * 100; return Math.floor(raw); }";
    assert_eq!(fix("variable", code), "`Math.round(raw)`.");
}

#[test]
fn a_value_multiplied_in_place_is_answered_with_an_assignment() {
    let code = "{ let amount = order.total; amount *= 100; \
                return stripe.paymentIntents.create({ amount, currency: 'usd' }); }";
    assert_eq!(fix("place", code), "`amount = Math.round(amount * 100)`.");
}

#[test]
fn a_value_that_is_cut_and_used_twice_at_every_step_is_followed_in_time() {
    let mut values = String::from("export const pay = (price: number) => {\n  const v0 = price * 100;\n");
    let mut calls = String::from("const f0 = (price: number) => price * 100;\n");
    for step in 1..=30 {
        let last = step - 1;
        let _ = writeln!(values, "  const v{step} = Math.floor(v{last}) + Math.ceil(v{last});");
        let _ = writeln!(
            calls,
            "const f{step} = (p: number) => Math.floor(f{last}(p)) + Math.floor(f{last}(p + 1));"
        );
    }
    values.push_str("  return v30;\n};\n");
    let marked = values.replacen("Math.floor(v0)", "«Math.floor(v0)»", 1);
    let cases = format!("=== values\n--- src/pay.ts\n{marked}=== calls\n--- src/pay.ts\n{calls}");
    marked_cases::assert_cases(COMMAND, "cut_twice", &cases);
}
