//! What `payment-amount-from-request` reports and leaves alone. `« »` in a case marks the expression it reports; a case
//! without marks is silent. The rule reads one project at a time, so every case is a project of its own.
mod payment_amount;

use payment_amount::{assert_cases, messages, stress};

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            assert_cases(
                stringify!($name),
                include_str!(concat!("payment_amount/", $file, ".txt")),
            );
        }
    };
}

cases!(
    the_price_is_followed_from_the_request_of_every_framework,
    "reported/frameworks"
);
cases!(
    the_price_is_followed_from_netlify_and_aws_lambda_handlers,
    "reported/serverless"
);
cases!(every_payment_provider_counts, "reported/providers");
cases!(checks_that_do_not_know_the_price_change_nothing, "reported/unchecked");
cases!(the_price_is_followed_through_values_and_sums, "reported/values");
cases!(the_place_is_where_the_route_hands_the_price_over, "reported/helpers");

cases!(an_amount_that_the_buyer_may_choose_is_silent, "silent/chosen");
cases!(code_that_does_not_show_enough_is_silent, "silent/unclear");
cases!(a_price_that_the_server_knows_is_silent, "silent/stored");
cases!(a_price_compared_with_what_the_server_knows_is_silent, "silent/compared");
cases!(a_caller_who_may_set_prices_is_silent, "silent/seller");
cases!(an_amount_that_is_no_payment_of_a_request_is_silent, "silent/elsewhere");

cases!(right_and_wrong_routes_of_one_file_are_told_apart, "mixed/shop-server");
cases!(right_and_wrong_callers_of_one_module_are_told_apart, "mixed/next-app");
cases!(right_and_wrong_handlers_of_one_service_are_told_apart, "mixed/nest-app");

cases!(prices_are_followed_beyond_the_designed_cases, "beyond/reported");
cases!(server_prices_are_known_beyond_the_designed_cases, "beyond/silent");
cases!(totals_and_bare_amounts_are_judged_by_what_they_hold, "beyond/review-1");
cases!(schema_checks_counts_and_clamps_are_read, "beyond/review-2");
cases!(context_values_defaults_and_counts_are_told_apart, "beyond/review-3");
cases!(
    re_exports_are_followed_and_those_who_set_prices_are_left_alone,
    "beyond/review-4"
);

#[test]
fn helpers_that_call_each_other_are_read_the_same_way_every_time() {
    let cases = include_str!("payment_amount/beyond/review-3.txt");
    let first = &cases[..cases.find("=== a body parsed").expect("a second case")];
    (0..30).for_each(|_| assert_cases("cycle", first));
}

#[test]
fn hostile_and_long_code_ends_in_time() {
    stress::values_that_hold_themselves_end();
    stress::classes_and_schemas_that_repeat_end();
    stress::long_handlers_end();
}

fn expected(value: &str, provider: &str) -> String {
    format!(
        "`{value}` comes from the request and is charged through {provider} without being compared with a price the \
         server knows, so the buyer can change it and pay almost nothing. Take the price from what the server stores \
         for the item, or compare the two before the payment is created."
    )
}

#[test]
fn the_message_names_the_value_and_the_provider_and_says_what_to_do() {
    let stripe = "import { stripe } from './stripe';
export async function pay(req, res) {
  const { items } = req.body;
  await stripe.checkout.sessions.create({
    line_items: items.map((item) => ({ price_data: { unit_amount: Math.round(item.price * 100) } })),
  });
}
";
    assert_eq!(messages("stripe", stripe), [expected("item.price", "Stripe")]);
    let razorpay = "import Razorpay from 'razorpay';
const razorpay = new Razorpay({ key_id: process.env.ID, key_secret: process.env.SECRET });
export async function pay(req, res) {
  await razorpay.orders.create({ amount: req.body.total, currency: 'INR' });
}
";
    assert_eq!(messages("razorpay", razorpay), [expected("req.body.total", "Razorpay")]);
    let paypal = "import paypal from '@paypal/checkout-server-sdk';
export async function pay(req, res) {
  const request = new paypal.orders.OrdersCreateRequest();
  request.requestBody({ purchase_units: [{ amount: { currency_code: 'USD', value: req.body.total } }] });
}
";
    assert_eq!(messages("paypal", paypal), [expected("req.body.total", "PayPal")]);
    let mercado_pago = "import { MercadoPagoConfig, Preference } from 'mercadopago';
const preference = new Preference(new MercadoPagoConfig({ accessToken: process.env.TOKEN }));
export async function pay(req, res) {
  await preference.create({ body: { items: [{ id: '1', quantity: 1, unit_price: req.body.price }] } });
}
";
    assert_eq!(
        messages("mercado-pago", mercado_pago),
        [expected("req.body.price", "Mercado Pago")]
    );
}

#[test]
fn a_handed_over_object_is_named_with_the_field_that_is_charged() {
    let handed_over = "import { stripe } from './stripe';
const charge = ({ price }: { price: number }) => stripe.paymentIntents.create({ amount: price, currency: 'usd' });
export async function pay(req, res) {
  const purchase = req.body;
  await charge(purchase);
}
";
    assert_eq!(messages("object", handed_over), [expected("purchase.price", "Stripe")]);
}

#[test]
fn the_message_blames_the_part_that_the_buyer_sets() {
    let of = |case, amount: &str| {
        let text = format!(
            "import {{ db }} from './db';
import {{ stripe }} from './stripe';
const VAT = 1.19;
const sum = (items) => items.reduce((all, item) => all + item.price, 0);
export async function pay(req, res) {{
  const {{ productId, items, price, taxes }} = req.body;
  const product = await db.product.findUnique({{ where: {{ id: productId }} }});
  await stripe.paymentIntents.update(product.intentId, {{ amount: {amount} }});
}}
"
        );
        messages(case, &text)
    };
    assert_eq!(of("taxes", "product.price + taxes"), [expected("taxes", "Stripe")]);
    assert_eq!(of("constant", "Math.round(price * VAT)"), [expected("price", "Stripe")]);
    assert_eq!(of("sum", "sum(items)"), [expected("items", "Stripe")]);
}

#[test]
fn a_payment_over_http_names_its_provider() {
    let paypal = "import { base, headers } from './paypal';
export async function pay(req, res) {
  const purchase_units = [{ amount: { currency_code: 'USD', value: req.body.total } }];
  const body = JSON.stringify({ intent: 'CAPTURE', purchase_units });
  res.json(await fetch(`${base}/v2/checkout/orders`, { method: 'POST', headers, body }));
}
";
    assert_eq!(messages("paypal-http", paypal), [expected("req.body.total", "PayPal")]);
}

#[test]
fn a_url_with_a_value_in_it_stays_a_url_beside_another_text_of_that_value() {
    let paypal = "import axios from 'axios';
export async function pay(req, res) {
  const id = req.body.id;
  const url = req.body.live ? `https://api-m.paypal.com/v2/checkout/orders?ref=${id}` : '' + id;
  await axios.post(url, { purchase_units: [{ amount: { value: req.body.price } }] });
}
";
    assert_eq!(
        messages("paypal-either", paypal),
        [expected("req.body.price", "PayPal")]
    );
}

#[test]
fn a_lambda_handler_names_the_event_value() {
    let lambda = "const stripe = require('stripe')(process.env.STRIPE_SECRET_KEY);
exports.handler = async (event) => {
  await stripe.paymentIntents.create({ amount: Number(event.queryStringParameters.price), currency: 'usd' });
  return { statusCode: 200 };
};
";
    assert_eq!(
        messages("lambda-query", lambda),
        [expected("event.queryStringParameters.price", "Stripe")]
    );
    let helper = "const stripe = require('stripe')(process.env.STRIPE_SECRET_KEY);
function charge(event) {
  const price = new URLSearchParams(event.rawQueryString).get('price');
  return stripe.paymentIntents.create({ amount: Number(price), currency: 'usd' });
}
exports.handler = async (event) => {
  await charge(event);
  return { statusCode: 200 };
};
";
    assert_eq!(
        messages("lambda-helper-raw-query", helper),
        [expected("event.rawQueryString.price", "Stripe")]
    );
}
