use super::flow::{Sink, Way};
use super::product::Product;
use super::value::Value;
use crate::typescript::support::nodes::Nodes;
use oxc_span::GetSpan;

const EXAMPLE: &str = "`19.99 * 100` is `1998.9999999999998`";

fn rank(way: &Way) -> u8 {
    match way {
        Way::Down | Way::Up => 0,
        Way::Big => 1,
        Way::Sent(_) => 2,
        Way::Kept => 3,
        Way::Compared => 4,
    }
}

fn counts(value: &Value, sink: &Sink) -> bool {
    match &sink.way {
        Way::Down | Way::Up => {
            !value.is_derived() && (value.money || (value.plain && (value.owned || sink.cents)) || sink.paid)
        }
        Way::Sent(_) => true,
        Way::Big => value.money || value.plain || sink.paid,
        Way::Kept | Way::Compared => value.money || value.plain,
    }
}

pub fn chosen<'s>(product: &Product, value: &Value, sinks: &'s [Sink]) -> Option<(u32, &'s Sink)> {
    let sink = sinks
        .iter()
        .filter(|sink| counts(value, sink))
        .min_by_key(|sink| rank(&sink.way))?;
    let place = match sink.way {
        Way::Down | Way::Up | Way::Big => sink.span,
        _ => product.span,
    };
    Some((place.start, sink))
}

fn fix(nodes: &Nodes, product: &Product, sink: &Sink) -> String {
    match (&product.in_place, sink.inner) {
        (_, Some(inner)) => format!("Math.round({})", nodes.text(inner)),
        (Some(target), None) => {
            let name = nodes.text(target.span());
            format!("{name} = Math.round({name} * 100)")
        }
        (None, None) => format!("Math.round({})", nodes.text(product.span)),
    }
}

pub fn message(nodes: &Nodes, product: &Product, sink: &Sink) -> String {
    let fix = fix(nodes, product, sink);
    let place = match sink.way {
        Way::Down | Way::Up | Way::Big => sink.span,
        _ => product.span,
    };
    let marked = nodes.text(place);
    match &sink.way {
        Way::Down => {
            format!("`{marked}` makes some prices one cent lower: {EXAMPLE}, which becomes 1998. Round it: `{fix}`.")
        }
        Way::Up => format!(
            "`{marked}` makes some prices one cent higher: `1.1 * 100` is `110.00000000000001`, which becomes 111. \
             Round it: `{fix}`."
        ),
        Way::Big => format!(
            "`{marked}` throws for some prices: {EXAMPLE}, and BigInt takes whole numbers only. Round it: \
             `BigInt({fix})`."
        ),
        Way::Sent(service) => format!(
            "`{marked}` is not always a whole number: {EXAMPLE}, and {service} takes whole numbers only, so it \
             refuses some prices. Round it: `{fix}`."
        ),
        Way::Kept => format!("`{marked}` is not always a whole number of cents: {EXAMPLE}. Round it: `{fix}`."),
        Way::Compared => {
            format!("`{marked}` never equals the paid amount for some prices: {EXAMPLE}. Round it: `{fix}`.")
        }
    }
}
