use super::providers::payment;
use super::words;
use crate::typescript::support::words::words as split;
use crate::typescript::value_flow::{Call, Origin, Place, Rules, Shape, Value};
use std::collections::HashSet;
use std::rc::Rc;

const PRICE_NAMES: [&str; 8] = ["price", "prices", "total", "subtotal", "cost", "fare", "fee", "fees"];

struct Candidate {
    provider: &'static str,
    origins: Vec<Origin>,
    written: Option<Place>,
    priced: bool,
    call: Place,
    texts: Vec<Rc<str>>,
}

pub struct Finding {
    pub place: Place,
    pub value: String,
    pub provider: &'static str,
}

pub struct Judge {
    frame: Place,
    candidates: Vec<Candidate>,
    checked: HashSet<String>,
    bought: bool,
    pub silenced: bool,
}

fn named_like_a_price(origin: &Origin) -> bool {
    let found = split(&origin.path);
    let single = |word: &String| PRICE_NAMES.contains(&word.as_str());
    found.iter().any(single) || found.windows(2).any(|pair| pair[0] == "unit" && pair[1] == "amount")
}

fn pieces(origin: &Origin) -> bool {
    words::counts_pieces(&origin.path) || words::counts_pieces(&origin.name)
}

fn is_nothing(value: &Value) -> bool {
    matches!(&value.shape, Shape::Literal(text) if matches!(&**text, "" | "0"))
}

fn literal_role(value: &Value) -> bool {
    matches!(&value.shape, Shape::Literal(text) if words::is_role(text) && !text.contains(' '))
}

impl Judge {
    pub fn new(frame: Place) -> Judge {
        Judge {
            frame,
            candidates: Vec::new(),
            checked: HashSet::new(),
            bought: false,
            silenced: false,
        }
    }

    fn mark(&mut self, value: &Value) {
        self.checked
            .extend(value.reaching().into_iter().map(|origin| origin.path));
    }

    fn is_checked(&self, path: &str) -> bool {
        self.checked.iter().any(|known| {
            path.strip_prefix(known.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
        })
    }

    fn lexical(&self, place: Place) -> bool {
        place.0 == self.frame.0 && self.frame.1.start <= place.1.start && place.1.end <= self.frame.1.end
    }

    fn judged(&self, candidate: &Candidate) -> Option<Finding> {
        let chosen = |text: &str| words::lets_the_buyer_choose(text);
        if candidate.texts.iter().any(|text| chosen(text)) {
            return None;
        }
        if candidate
            .origins
            .iter()
            .any(|origin| chosen(&origin.name) || chosen(&origin.path))
        {
            return None;
        }
        let open: Vec<&Origin> = candidate
            .origins
            .iter()
            .filter(|origin| !self.is_checked(&origin.path) && !pieces(origin))
            .collect();
        let listed = open.iter().any(|origin| origin.path.contains("[]"));
        let picked = open
            .iter()
            .find(|origin| named_like_a_price(origin))
            .or_else(|| open.first())?;
        if !self.bought && !candidate.priced && !listed && !open.iter().any(|origin| named_like_a_price(origin)) {
            return None;
        }
        let fallback = candidate.written.unwrap_or(candidate.call);
        let place = if self.lexical(candidate.call) {
            fallback
        } else {
            picked.handed.unwrap_or(fallback)
        };
        Some(Finding {
            place,
            value: picked.name.clone(),
            provider: candidate.provider,
        })
    }

    pub fn findings(&self) -> Vec<Finding> {
        if self.silenced {
            return Vec::new();
        }
        self.candidates
            .iter()
            .filter_map(|candidate| self.judged(candidate))
            .collect()
    }
}

impl<'a> Rules<'a> for Judge {
    fn call(&mut self, call: &Call<'_, 'a>) -> Option<Value<'a>> {
        let name = call.segments.last().map_or_default(String::as_str);
        if words::asks_for_a_role(name) || words::checks_a_signature(name) {
            self.silenced = true;
        }
        for argument in call.arguments {
            if let Shape::Object(object) = &argument.shape
                && let Some(filter) = object.fields.get("where")
            {
                self.mark(&filter.value);
            }
        }
        let signed = call.arguments.first().is_some_and(|token| !token.origins.is_empty());
        if name == "verify" && signed && call.segments.first().is_some_and(|owner| owner.contains("jwt")) {
            return Some(Value::server());
        }
        let found = payment(call)?;
        for (value, written) in found.amounts {
            let origins = value.reaching();
            if !origins.is_empty() {
                self.candidates.push(Candidate {
                    provider: found.provider,
                    origins,
                    written,
                    priced: value.priced,
                    call: (call.module, call.expression.span),
                    texts: found.texts.clone(),
                });
            }
        }
        Some(found.answer)
    }

    fn opaque(&mut self, name: &str, arguments: &[Value<'a>]) {
        if !words::only_stores_or_answers(name) {
            for argument in arguments {
                self.mark(argument);
            }
        }
    }

    fn compare(&mut self, equality: bool, left: &Value<'a>, right: &Value<'a>) {
        if left.secret || right.secret || literal_role(left) || literal_role(right) {
            self.silenced = true;
        }
        if is_nothing(left) || is_nothing(right) {
            return;
        }
        let literal = |value: &Value| matches!(value.shape, Shape::Literal(_));
        let record = left.stored || right.stored;
        if record || (equality && (literal(left) || literal(right))) {
            self.mark(left);
            self.mark(right);
        }
    }

    fn limit(&mut self) {
        self.silenced = true;
    }

    fn read(&mut self, key: &str, from_caller: bool) {
        if from_caller && words::names_something_bought(key) {
            self.bought = true;
        }
        if matches!(key, "isAdmin" | "isStaff" | "isMerchant" | "isSuperAdmin") {
            self.silenced = true;
        }
    }
}
