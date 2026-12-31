use super::calls::call;
use super::opaque;
use super::{Judge, Kind, VERIFIED, claims_in, is_ignored, tokens_in};
use crate::typescript::value_flow::{Call, Rules, Shape, Value, Write};

const REFUSALS: [&str; 13] = [
    "throw ",
    "401",
    "403",
    "redirect",
    "return false",
    "return null",
    "return;",
    "disconnect",
    "next(new",
    "next(err",
    "Unauthorized",
    "Forbidden",
    "status(4",
];

/// How a response turns the caller away, whether or not the code returns after it.
const ANSWERS_NO: [&str; 4] = ["status(401", "status(403", "sendStatus(401", "sendStatus(403"];

/// Whether an arm only turns the caller away: it goes on nowhere, and answers no or hands an error on.
fn turns_away(arm: &str) -> bool {
    let mut goes_on = arm.split("next(").skip(1);
    let carries_on = goes_on.any(|after| after.starts_with(')') || after.starts_with("null"));
    let hands_error = ["next({", "next(new ", "next(err"]
        .iter()
        .any(|word| arm.contains(word));
    let chooses = arm.contains("if (") || arm.contains("if(");
    !carries_on && !chooses && (hands_error || ANSWERS_NO.iter().any(|word| arm.contains(word)))
}

/// How the handler of a failed check says no. A word in a log line says nothing.
const REFUSED: [&str; 14] = [
    "throw ",
    "401",
    "403",
    "redirect",
    "return false",
    "return null",
    "return;",
    "disconnect",
    "next(new",
    "next(err",
    "status(4",
    "res.send(",
    "reply.send(",
    ").send(",
];

/// Properties of a request that only a logger reads.
const LOGGED: [&str; 5] = ["customProps", "log", "logContext", "logger", "logMeta"];

impl Judge {
    /// Every claim of a value is trusted with `kind`, apart from those that say nothing about the caller.
    pub fn trusted(&mut self, value: &Value, kind: Kind) {
        for (id, field) in claims_in(value) {
            if !field.as_deref().is_some_and(is_ignored) {
                self.trust(id, kind, field);
            }
        }
    }

    /// Verifies the tokens that the claims of a value were decoded from.
    fn verify_decoded(&mut self, value: &Value) {
        for (id, _) in claims_in(value) {
            let found = self.candidates.get(id).map(|one| one.tokens.clone());
            self.verify(found.unwrap_or_default());
        }
    }

    /// The claims that a refusal or a choice depends on.
    fn decides(&mut self, test: &Value, refuses: bool) {
        for (id, field) in claims_in(test) {
            match field {
                Some(field) if !is_ignored(&field) => self.trust(id, Kind::LetsIn, Some(field)),
                None if refuses => self.trust(id, Kind::Readable, None),
                _ => {}
            }
        }
    }
}

impl<'a> Rules<'a> for Judge {
    fn call(&mut self, site: &Call<'_, 'a>) -> Option<Value<'a>> {
        call(self, site)
    }

    fn returned(&mut self, site: &Call<'_, 'a>, found: Value<'a>) -> Value<'a> {
        opaque::returned(self, site, found)
    }

    fn opaque(&mut self, _name: &str, _arguments: &[Value<'a>]) {}

    fn compare(&mut self, equality: bool, left: &Value<'a>, right: &Value<'a>) {
        if !equality {
            return;
        }
        for (one, other) in [(left, right), (right, left)] {
            if other.is_only_stored() {
                self.verify(tokens_in(one));
            }
            if other.reaching().iter().any(|origin| origin.path.starts_with(VERIFIED)) {
                self.verify_decoded(one);
            }
        }
    }

    fn read(&mut self, _key: &str, _from_caller: bool) {}

    fn limit(&mut self) {}

    fn decided(&mut self, inputs: &[&Value<'a>]) -> Value<'a> {
        let mut origins = Vec::new();
        for origin in inputs.iter().flat_map(|input| input.reaching()) {
            if super::claim(&origin.path).is_some() && !origins.contains(&origin) {
                origins.push(origin);
            }
        }
        Value::scalar(origins, false, false)
    }

    fn condition(&mut self, test: &Value<'a>, text: &'a str, arms: Option<&'a str>) {
        let development = text.contains("development") && text.contains("===");
        self.expect_development(development);
        match arms {
            Some(arms) => {
                if REFUSALS.iter().any(|word| arms.contains(word)) {
                    self.decides(test, true);
                }
            }
            None => self.decides(test, false),
        }
    }

    fn open(&mut self) {
        self.open_branch();
    }

    fn arm(&mut self, text: &'a str) {
        if turns_away(text) {
            self.refuses();
        }
    }

    fn close(&mut self, exits: bool) {
        self.close_arm(exits);
    }

    fn merge(&mut self) {
        self.merge_branch();
    }

    fn caught(&mut self, handler: &'a str) {
        if REFUSED.iter().any(|word| handler.contains(word)) {
            self.refuses();
        }
        let expired = handler.contains("Expired") || handler.contains("ERR_JWT_EXPIRED");
        if expired && (handler.contains("throw ") || REFUSED.iter().any(|word| handler.contains(word))) {
            self.keep_first_arm();
        }
    }

    fn stored(&mut self, write: &Write<'_, 'a>) -> bool {
        let base = write.base;
        let of_request =
            matches!(base.shape, Shape::Caller) && claims_in(base).is_empty() && !LOGGED.contains(&write.key);
        let mut parts = write.object.split(['.', '?', '[']).skip(1);
        let kept = parts.any(|part| part == "locals" || part == "session");
        if !(of_request || kept) || claims_in(write.value).is_empty() {
            return false;
        }
        let kind = if write.object.contains(".session") {
            Kind::Token
        } else {
            Kind::User
        };
        self.trusted(write.value, kind);
        true
    }

    fn constructed(&mut self, function: &Value<'a>, arguments: &[Value<'a>]) {
        if let Shape::Foreign { name, .. } = &function.shape
            && name.ends_with("SignJWT")
        {
            for argument in arguments {
                self.trusted(argument, Kind::Token);
            }
        }
    }
}
