use crate::typescript::value_flow::{Call, Field, Place, Shape, Value};
use std::rc::Rc;

pub struct Found<'a> {
    pub provider: &'static str,
    pub amounts: Vec<(Value<'a>, Option<Place>)>,
    pub texts: Vec<Rc<str>>,
    pub answer: Value<'a>,
}

const STRIPE_LINES: [&[&str]; 3] = [
    &["line_items", "price_data", "unit_amount"],
    &["line_items", "price_data", "unit_amount_decimal"],
    &["line_items", "amount"],
];
const SHIPPING: &[&str] = &["shipping_options", "shipping_rate_data", "fixed_amount", "amount"];
const PAYPAL_HTTP: &str = "/v2/checkout/orders";

fn walk<'a>(value: &Value<'a>, place: Option<Place>, path: &[&str], found: &mut Vec<(Value<'a>, Option<Place>)>) {
    let Some((key, rest)) = path.split_first() else {
        found.push((value.clone(), place));
        return;
    };
    match &value.shape {
        Shape::List(element) => walk(element, place, path, found),
        Shape::Object(object) => match (object.fields.get(*key), &object.rest) {
            (Some(field), _) => walk(&field.value, field.written.or(place), rest, found),
            (None, Some(spread)) => walk(spread, place, path, found),
            (None, None) => {}
        },
        Shape::Caller => found.push((value.clone(), place)),
        _ => {}
    }
}

fn prices_in_lines<'a>(value: &Value<'a>, place: Option<Place>, found: &mut Vec<(Value<'a>, Option<Place>)>) {
    let mut lines = Vec::new();
    walk(value, place, &["line_items", "price"], &mut lines);
    found.extend(lines.into_iter().filter_map(|(value, place)| match value.shape {
        Shape::Price(field) => Some((field.value.clone(), field.written.or(place))),
        _ => None,
    }));
}

fn source<'c>(call: &'c Call) -> (&'c str, &'c str) {
    match call.receiver.map(|receiver| &receiver.shape) {
        Some(Shape::Foreign { source, name, .. }) => (source, name),
        _ => ("", ""),
    }
}

fn mentions(call: &Call, word: &str) -> bool {
    source(call).0.to_ascii_lowercase().contains(word)
        || call
            .segments
            .iter()
            .any(|segment| segment.to_ascii_lowercase().contains(word))
}

fn ends(call: &Call, tail: &[&str]) -> bool {
    let from = call.segments.len().checked_sub(tail.len());
    from.is_some_and(|from| {
        call.segments[from..]
            .iter()
            .zip(tail)
            .all(|(segment, wanted)| segment == wanted)
    })
}

fn found<'a>(call: &Call<'_, 'a>, provider: &'static str, at: usize, paths: &[&[&str]]) -> Option<Found<'a>> {
    let argument = call.arguments.get(at)?;
    let place = call.written.get(at).copied().flatten();
    let mut amounts = Vec::new();
    for path in paths {
        walk(argument, place, path, &mut amounts);
    }
    let mut texts = Vec::new();
    call.arguments
        .iter()
        .for_each(|argument| argument.literals(0, &mut texts));
    Some(Found {
        provider,
        amounts,
        texts,
        answer: Value::server(),
    })
}

fn stripe<'a>(call: &Call<'_, 'a>) -> Option<Found<'a>> {
    if ends(call, &["paymentIntents", "create"]) || ends(call, &["shippingRates", "create"]) {
        let path: &[&str] = if mentions(call, "shipping") {
            &["fixed_amount", "amount"]
        } else {
            &["amount"]
        };
        return found(call, "Stripe", 0, &[path]);
    }
    if ends(call, &["paymentIntents", "update"]) {
        return found(call, "Stripe", 1, &[&["amount"]]);
    }
    if ends(call, &["charges", "create"]) && mentions(call, "stripe") {
        return found(call, "Stripe", 0, &[&["amount"]]);
    }
    if ends(call, &["checkout", "sessions", "create"]) {
        let mut paths: Vec<&[&str]> = STRIPE_LINES.to_vec();
        paths.push(SHIPPING);
        let mut checkout = found(call, "Stripe", 0, &paths)?;
        let place = call.written.first().copied().flatten();
        prices_in_lines(call.arguments.first()?, place, &mut checkout.amounts);
        return Some(checkout);
    }
    if ends(call, &["prices", "create"]) {
        let price = found(call, "Stripe", 0, &[&["unit_amount"], &["unit_amount_decimal"]])?;
        let (value, written) = price.amounts.into_iter().next()?;
        let answer = Value::shaped(Shape::Price(Rc::new(Field { value, written })));
        return Some(Found {
            amounts: Vec::new(),
            answer,
            ..price
        });
    }
    None
}

fn paypal<'a>(call: &Call<'_, 'a>) -> Option<Found<'a>> {
    let method = call.segments.last().map(String::as_str).unwrap_or_default();
    let (from, name) = source(call);
    if method == "requestBody" && name.contains("OrdersCreateRequest") {
        return found(call, "PayPal", 0, &[&["purchase_units", "amount", "value"]]);
    }
    let controller = name.contains("OrdersController") || from.contains("paypal");
    if matches!(method, "createOrder" | "ordersCreate") && controller {
        return found(call, "PayPal", 0, &[&["body", "purchaseUnits", "amount", "value"]]);
    }
    let body: &[&str] = match call.segments {
        [only] if only == "fetch" => &["body", "purchase_units", "amount", "value"],
        [.., last] if last == "post" => &["purchase_units", "amount", "value"],
        _ => return None,
    };
    let Some(Shape::Literal(url)) = call.arguments.first().map(|url| &url.shape) else {
        return None;
    };
    let after = url.split_once(PAYPAL_HTTP)?.1;
    (after.is_empty() || after.starts_with('?'))
        .then(|| found(call, "PayPal", 1, &[body]))
        .flatten()
}

fn mercado_pago<'a>(call: &Call<'_, 'a>) -> Option<Found<'a>> {
    if call.segments.last().is_none_or(|method| method != "create") || !mentions(call, "mercadopago") {
        return None;
    }
    let name = source(call).1;
    if name.contains("Refund") || mentions(call, "refund") {
        return None;
    }
    found(
        call,
        "Mercado Pago",
        0,
        &[
            &["body", "items", "unit_price"],
            &["body", "shipments", "cost"],
            &["body", "transaction_amount"],
            &["items", "unit_price"],
            &["shipments", "cost"],
            &["transaction_amount"],
        ],
    )
}

pub fn payment<'a>(call: &Call<'_, 'a>) -> Option<Found<'a>> {
    if ends(call, &["orders", "create"]) && mentions(call, "razorpay") {
        return found(call, "Razorpay", 0, &[&["amount"]]);
    }
    stripe(call).or_else(|| paypal(call)).or_else(|| mercado_pago(call))
}
