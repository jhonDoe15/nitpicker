use super::Judge;
use crate::rust::rules::support::{callee, declaration};
use crate::wording::words;

const MAKERS: &[&str] = &[
    "new_v4",
    "now_v7",
    "new_v7",
    "nanoid",
    "thread_rng",
    "random",
    "ulid",
    "cuid",
    "try_fill_bytes",
];
const MADE: &[&str] = &[
    "secret", "key", "keys", "token", "salt", "password", "uuid", "code", "keypair", "seed",
];

fn is_maker(name: &str, on: &str) -> bool {
    let words = words(name);
    let is_generated = words.first().is_some_and(|word| word == "generate" || word == "random");
    let made = |text: &str| crate::wording::has_word(text, MADE);
    MAKERS.contains(&name) || is_generated && (made(name) || made(on))
}

impl Judge<'_, '_> {
    fn has_random(&self, region: u32) -> bool {
        let view = self.view;
        view.below(region).any(|node| match view.kind(node) {
            "call_expression" => {
                let on = view.field(node, "function").map_or("", |function| view.text(function));
                is_maker(callee(view, node).unwrap_or_default(), on)
            }
            _ => false,
        })
    }

    pub fn gives_random(&self, call: u32) -> bool {
        let view = self.view;
        self.has_random(call)
            || view
                .below(call)
                .filter(|node| view.kind(*node) == "identifier")
                .any(|name| {
                    let holder = declaration(view, name, view.text(name));
                    let value = holder.and_then(|holder| view.field(holder, "value"));
                    value.is_some_and(|value| self.has_random(value))
                })
    }
}
